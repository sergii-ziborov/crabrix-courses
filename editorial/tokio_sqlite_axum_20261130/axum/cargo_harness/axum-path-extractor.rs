//! Crabrix's own check of `axum-path-extractor` (cargo-harness-v1). The app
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

async fn call(app: &::axum::Router, method: &str, uri: &str, body: &str) -> Reply {
    let what = ::std::format!("{method} {uri}");
    let request = ::axum::http::Request::builder()
        .method(method)
        .uri(uri)
        .body(::axum::body::Body::from(::std::string::String::from(body)))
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

async fn expect(
    app: &::axum::Router,
    method: &str,
    uri: &str,
    sent: &str,
    status: u16,
    body: &str,
) {
    let reply = call(app, method, uri, sent).await;
    ::std::assert!(
        reply.status == status && reply.body == body,
        "crabrix check: {method} {uri} answered {} {:?}, expected {status} {body:?}",
        reply.status,
        reply.body
    );
}

async fn rejected(app: &::axum::Router, method: &str, uri: &str) {
    let reply = call(app, method, uri, "x").await;
    ::std::assert!(
        reply.status == 400,
        "crabrix check: {method} {uri} answered {} {:?}; a capture that is not a u32 must be rejected with 400",
        reply.status,
        reply.body
    );
}

pub fn run() {
    let router = app();
    block(async {
        expect(&router, "GET", "/tasks/41", "", 200, "task 41").await;
        expect(&router, "GET", "/tasks/0", "", 200, "task 0").await;
        expect(
            &router,
            "GET",
            "/tasks/4294967295",
            "",
            200,
            "task 4294967295",
        )
        .await;
        expect(
            &router,
            "GET",
            "/users/zoe/tasks/12",
            "",
            200,
            "zoe owns task 12",
        )
        .await;
        let decoded = "ann lee owns task 3";
        expect(&router, "GET", "/users/ann%20lee/tasks/3", "", 200, decoded).await;
        let note = "note for task 8: water plants";
        expect(&router, "POST", "/tasks/8/notes", "water plants", 201, note).await;
        expect(
            &router,
            "POST",
            "/tasks/2/notes",
            "",
            201,
            "note for task 2: ",
        )
        .await;
        let raw = "term=axum&page=3";
        expect(&router, "GET", "/search?term=axum&page=3", "", 200, raw).await;
        expect(&router, "GET", "/search?q=a%20b", "", 200, "q=a%20b").await;
        expect(&router, "GET", "/search", "", 200, "no query").await;
        for uri in [
            "/tasks/seven",
            "/tasks/-1",
            "/tasks/4294967296",
            "/tasks/4.5",
        ] {
            rejected(&router, "GET", uri).await;
        }
        rejected(&router, "GET", "/users/zoe/tasks/x").await;
        rejected(&router, "POST", "/tasks/x/notes").await;
    });
    println!("axum-path-extractor: verified");
}
