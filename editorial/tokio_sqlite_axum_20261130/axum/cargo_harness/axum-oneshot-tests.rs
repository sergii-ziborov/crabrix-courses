//! Crabrix's own check of `axum-oneshot-tests` (cargo-harness-v1). The app
//! compiles it as `src/crabrix_check.rs` beside the learner's code and runs
//! it after the learner's `main`. The lab is the learner's `send` helper, so
//! the check calls `send` on a router of its own that echoes what arrived,
//! and on the lab's app with fresh state. It trusts nothing that `main`
//! printed. Macros are called by their `::std` path, so a `macro_rules!` in
//! the learner's file cannot replace them.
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
/// `send` that never returns fails the check instead of hanging the run.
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
    ::std::panic!("crabrix check: {what} did not return within {TURNS} scheduler turns");
}

/// Answers 202 with the method, URI and body it received.
async fn echo(
    method: ::axum::http::Method,
    uri: ::axum::http::Uri,
    body: ::std::string::String,
) -> (::axum::http::StatusCode, ::std::string::String) {
    let text = ::std::format!("{method} {uri} [{body}]");
    (::axum::http::StatusCode::ACCEPTED, text)
}

async fn teapot() -> (::axum::http::StatusCode, &'static str) {
    (::axum::http::StatusCode::IM_A_TEAPOT, "fallback")
}

fn echo_router() -> ::axum::Router {
    ::axum::Router::new()
        .route("/echo/{*rest}", ::axum::routing::any(echo))
        .fallback(teapot)
}

/// The learner's `send`, bounded, and its answer compared with one assertion.
async fn expect(
    app: &::axum::Router,
    method: &str,
    uri: &str,
    body: &str,
    status: u16,
    text: &str,
) {
    let what = ::std::format!("send(app, {method:?}, {uri:?}, {} bytes)", body.len());
    let (found, answer) = within(&what, send(app, method, uri, body)).await;
    ::std::assert!(
        found.as_u16() == status && answer == text,
        "crabrix check: {what} returned {} {:?}, expected {status} {:?}",
        found.as_u16(),
        answer.chars().take(80).collect::<::std::string::String>(),
        text.chars().take(80).collect::<::std::string::String>()
    );
}

pub fn run() {
    let probe = echo_router();
    let notes = Notes::default();
    let notes_app = app(notes.clone());
    let large = "x".repeat(50_000);
    block(async {
        // Method, URI with its query, and body all reach the service.
        let put = "PUT /echo/a/b?x=1 [payload ü]";
        expect(&probe, "PUT", "/echo/a/b?x=1", "payload ü", 202, put).await;
        expect(&probe, "DELETE", "/echo/z", "", 202, "DELETE /echo/z []").await;
        let patch = "PATCH /echo/q [{\"k\":1}]";
        expect(&probe, "PATCH", "/echo/q", "{\"k\":1}", 202, patch).await;
        expect(&probe, "GET", "/nowhere", "", 418, "fallback").await;
        // A body much larger than the default buffer still comes back whole.
        let echoed = ::std::format!("POST /echo/big [{large}]");
        expect(&probe, "POST", "/echo/big", &large, 202, &echoed).await;
        // The lab's own app, with state the check created.
        expect(&notes_app, "GET", "/notes", "", 200, "0").await;
        expect(&notes_app, "POST", "/notes", "first", 201, "note 1").await;
        expect(&notes_app, "POST", "/notes", "second", 201, "note 2").await;
        expect(&notes_app, "GET", "/notes/2", "", 200, "second").await;
        expect(&notes_app, "GET", "/notes/3", "", 404, "note 3 not found").await;
        expect(&notes_app, "GET", "/notes", "", 200, "2").await;
    });
    let stored = notes
        .lock()
        .unwrap_or_else(|_| ::std::panic!("crabrix check: the notes lock is poisoned"))
        .clone();
    ::std::assert!(
        stored == ["first", "second"],
        "crabrix check: the notes are {stored:?}, expected the two posted bodies"
    );
    println!("axum-oneshot-tests: verified");
}
