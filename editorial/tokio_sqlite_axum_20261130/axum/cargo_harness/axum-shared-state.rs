//! Crabrix's own check of `axum-shared-state` (cargo-harness-v1). The app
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

async fn expect(app: &::axum::Router, label: &str, method: &str, uri: &str, body: &str) {
    let reply = call(app, method, uri).await;
    ::std::assert!(
        reply.status == 200 && reply.body == body,
        "crabrix check: {method} {uri} on {label} answered {} {:?}, expected 200 {body:?}",
        reply.status,
        reply.body
    );
}

fn stored(state: &AppState) -> u64 {
    *state
        .visits
        .lock()
        .unwrap_or_else(|_| ::std::panic!("crabrix check: the visit counter lock is poisoned"))
}

pub fn run() {
    let state = AppState::new("hello from the check");
    let fresh = AppState::new("a second service");
    let router = app(state.clone());
    let twin = app(state.clone());
    let copy = router.clone();
    let other = app(fresh.clone());
    block(async {
        expect(&router, "the router", "GET", "/visits", "0").await;
        expect(&router, "the router", "POST", "/visits", "1").await;
        expect(&router, "the router", "POST", "/visits", "2").await;
        // Reading does not count as a visit.
        expect(&router, "the router", "GET", "/visits", "2").await;
        expect(&router, "the router", "GET", "/visits", "2").await;
        // Routers built from clones of one state, and router clones, share it.
        expect(
            &twin,
            "a second router on the same state",
            "POST",
            "/visits",
            "3",
        )
        .await;
        expect(&copy, "a clone of the router", "POST", "/visits", "4").await;
        expect(&router, "the router", "GET", "/visits", "4").await;
        // A router with its own state counts on its own.
        expect(&other, "a router with fresh state", "GET", "/visits", "0").await;
        expect(&other, "a router with fresh state", "POST", "/visits", "1").await;
        expect(&router, "the router", "GET", "/visits", "4").await;
        let greeting = "hello from the check";
        expect(&router, "the router", "GET", "/greeting", greeting).await;
        expect(
            &other,
            "a router with fresh state",
            "GET",
            "/greeting",
            "a second service",
        )
        .await;
    });
    let (shared, separate) = (stored(&state), stored(&fresh));
    ::std::assert!(
        shared == 4 && separate == 1,
        "crabrix check: the states hold {shared} and {separate} visits, expected 4 and 1"
    );
    println!("axum-shared-state: verified");
}
