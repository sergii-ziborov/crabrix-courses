//! Crabrix's own check of `axum-task-service` (cargo-harness-v1). The app
//! compiles it as `src/crabrix_check.rs` beside the learner's code and runs
//! it after the learner's `main`. It builds its own state, sends its own
//! in-memory requests through `tower::ServiceExt::oneshot` and trusts nothing
//! that `main` printed. Macros are called by their `::std` path, so a
//! `macro_rules!` in the learner's file cannot replace them.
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
        "crabrix check: {method} {uri} with body {sent:?} answered {} {:?}, expected {status} {body:?}",
        reply.status,
        reply.body
    );
}

pub fn run() {
    let tasks = Tasks::default();
    let router = app(tasks.clone());
    block(async {
        expect(&router, "GET", "/tasks/7", "", 404, "task 7 not found").await;
        expect(
            &router,
            "POST",
            "/tasks/7",
            "  plan sprint\n",
            201,
            "created task 7",
        )
        .await;
        expect(&router, "GET", "/tasks/7", "", 200, "plan sprint").await;
        expect(
            &router,
            "POST",
            "/tasks/7",
            "plan sprint",
            200,
            "task 7 already exists",
        )
        .await;
        expect(
            &router,
            "POST",
            "/tasks/7",
            " plan sprint ",
            200,
            "task 7 already exists",
        )
        .await;
        expect(
            &router,
            "POST",
            "/tasks/7",
            "review",
            409,
            "task 7 has a different title",
        )
        .await;
        expect(&router, "GET", "/tasks/7", "", 200, "plan sprint").await;
        expect(
            &router,
            "POST",
            "/tasks/8",
            "",
            400,
            "title must not be empty",
        )
        .await;
        expect(
            &router,
            "POST",
            "/tasks/8",
            " \t\n ",
            400,
            "title must not be empty",
        )
        .await;
        expect(&router, "GET", "/tasks/8", "", 404, "task 8 not found").await;
        expect(&router, "POST", "/tasks/31", "ship", 201, "created task 31").await;
        expect(&router, "GET", "/tasks/31", "", 200, "ship").await;
        let reply = call(&router, "POST", "/tasks/seven", "x").await;
        ::std::assert!(
            reply.status == 400,
            "crabrix check: POST /tasks/seven answered {}, expected 400",
            reply.status
        );
        let reply = call(&router, "DELETE", "/tasks/7", "").await;
        ::std::assert!(
            reply.status == 405,
            "crabrix check: DELETE /tasks/7 answered {}, expected 405",
            reply.status
        );
        // A second service with its own map starts empty.
        let other = app(Tasks::default());
        expect(&other, "GET", "/tasks/7", "", 404, "task 7 not found").await;
    });
    let stored = tasks
        .lock()
        .unwrap_or_else(|_| ::std::panic!("crabrix check: the task map lock is poisoned"));
    let mut entries: ::std::vec::Vec<(u32, &str)> = stored
        .iter()
        .map(|(id, title)| (*id, title.as_str()))
        .collect();
    entries.sort();
    ::std::assert!(
        entries == [(7, "plan sprint"), (31, "ship")],
        "crabrix check: the map holds {entries:?}; only tasks 7 and 31 were accepted"
    );
    println!("axum-task-service: verified");
}
