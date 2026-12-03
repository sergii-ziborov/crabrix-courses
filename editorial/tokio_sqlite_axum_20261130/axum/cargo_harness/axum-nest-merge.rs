//! Crabrix's own check of `axum-nest-merge` (cargo-harness-v1). The app
//! compiles it as `src/crabrix_check.rs` beside the learner's code and runs
//! it after the learner's `main`. It sends its own in-memory requests through
//! `tower::ServiceExt::oneshot` and trusts nothing that `main` printed.
//! Macros are called by their `::std` path, so a `macro_rules!` in the
//! learner's file cannot replace them.
use super::*;

/// Scheduler turns one request may take before the check gives up.
const TURNS: usize = 1_000;

fn block<F: ::std::future::Future>(future: F) -> F::Output {
    ::tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("crabrix check: the runtime could not start")
        .block_on(future)
}

/// Polls `future` once per scheduler turn and fails after `TURNS` turns, so a
/// handler that never answers fails the check instead of hanging the run.
async fn within<F: ::std::future::Future>(what: &str, future: F) -> F::Output {
    let mut future = ::std::pin::pin!(future);
    for _ in 0..TURNS {
        let poll = ::std::future::poll_fn(|cx| {
            ::std::task::Poll::Ready(::std::future::Future::poll(future.as_mut(), cx))
        })
        .await;
        if let ::std::task::Poll::Ready(output) = poll {
            return output;
        }
        ::tokio::task::yield_now().await;
    }
    ::std::panic!("crabrix check: {what} did not answer within {TURNS} scheduler turns");
}

struct Reply {
    status: u16,
    body: ::std::string::String,
}

async fn call(app: &::axum::Router, method: &str, uri: &str) -> Reply {
    let what = ::std::format!("{method} {uri}");
    let request = ::axum::http::Request::builder()
        .method(method)
        .uri(uri)
        .body(::axum::body::Body::empty())
        .expect("crabrix check: the request could not be built");
    let response = match within(&what, ::tower::ServiceExt::oneshot(app.clone(), request)).await {
        Ok(response) => response,
        Err(never) => match never {},
    };
    let status = response.status().as_u16();
    let bytes = within(&what, ::axum::body::to_bytes(response.into_body(), 1 << 20))
        .await
        .unwrap_or_else(|_| ::std::panic!("crabrix check: {what}: the body could not be read"));
    let body = ::std::string::String::from_utf8(bytes.to_vec())
        .unwrap_or_else(|_| ::std::panic!("crabrix check: {what}: the body is not UTF-8"));
    Reply { status, body }
}

async fn expect(app: &::axum::Router, method: &str, uri: &str, status: u16, body: &str) {
    let reply = call(app, method, uri).await;
    ::std::assert!(
        reply.status == status && reply.body == body,
        "crabrix check: {method} {uri} answered {} {:?}, expected {status} {body:?}",
        reply.status,
        reply.body
    );
}

pub fn run() {
    const API: &str = "unknown API endpoint";
    const PAGE: &str = "page not found";
    let router = app();
    block(async {
        expect(&router, "GET", "/health", 200, "ok").await;
        // Nested handlers see the path below their prefix.
        expect(
            &router,
            "GET",
            "/api/v1/tasks",
            200,
            "all tasks (handler saw /)",
        )
        .await;
        expect(
            &router,
            "GET",
            "/api/v1/tasks/12",
            200,
            "task 12 (handler saw /12)",
        )
        .await;
        // The {user} capture of the nest prefix reaches the nested handler.
        expect(
            &router,
            "GET",
            "/api/v1/users/zoe/tasks",
            200,
            "tasks of zoe",
        )
        .await;
        expect(
            &router,
            "GET",
            "/api/v1/users/ann%20lee/tasks",
            200,
            "tasks of ann lee",
        )
        .await;
        // Unknown paths inside the API get the API's own fallback.
        expect(&router, "GET", "/api/v1/reports", 404, API).await;
        expect(&router, "GET", "/api/v1/tasks/12/notes", 404, API).await;
        expect(&router, "GET", "/api/v1/users/zoe", 404, API).await;
        // The prefix is written once, in app(), not again inside api().
        expect(&router, "GET", "/api/v1/api/v1/tasks", 404, API).await;
        // Everything else gets the outer fallback.
        expect(&router, "GET", "/api/v2/tasks", 404, PAGE).await;
        expect(&router, "GET", "/tasks", 404, PAGE).await;
        expect(&router, "GET", "/about", 404, PAGE).await;
        expect(&router, "POST", "/api/v1/tasks", 405, "").await;
    });
    println!("axum-nest-merge: verified");
}
