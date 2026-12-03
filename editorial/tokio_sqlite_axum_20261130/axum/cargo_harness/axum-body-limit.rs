//! Crabrix's own check of `axum-body-limit` (cargo-harness-v1). The app
//! compiles it as `src/crabrix_check.rs` beside the learner's code and runs
//! it after the learner's `main`. It sends its own in-memory requests through
//! `tower::ServiceExt::oneshot` and trusts nothing that `main` printed. The
//! limits are the lesson's numbers, not the learner's constants. Macros are
//! called by their `::std` path, so a `macro_rules!` in the learner's file
//! cannot replace them.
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

async fn call(app: &::axum::Router, uri: &str, body: ::std::string::String) -> Reply {
    let what = ::std::format!("POST {uri} with {} bytes", body.len());
    let request = ::axum::http::Request::builder()
        .method("POST")
        .uri(uri)
        .body(::axum::body::Body::from(body))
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
    uri: &str,
    sent: ::std::string::String,
    status: u16,
    body: &str,
) {
    let size = sent.len();
    let reply = call(app, uri, sent).await;
    ::std::assert!(
        reply.status == status && reply.body == body,
        "crabrix check: POST {uri} with {size} bytes answered {} {:?}, expected {status} {body:?}",
        reply.status,
        reply.body
    );
}

fn bytes(size: usize) -> ::std::string::String {
    "b".repeat(size)
}

pub fn run() {
    const TOO_LARGE: &str = "Failed to buffer the request body: length limit exceeded";
    const UPLOAD: &str = "uploads are limited to 32 bytes";
    let router = app();
    block(async {
        // Router-wide: 64 bytes.
        expect(&router, "/notes", bytes(1), 201, "note of 1 bytes").await;
        expect(&router, "/notes", bytes(64), 201, "note of 64 bytes").await;
        expect(&router, "/notes", bytes(65), 413, TOO_LARGE).await;
        expect(&router, "/notes", bytes(4096), 413, TOO_LARGE).await;
        // /title is tighter: 16 bytes.
        expect(&router, "/title", bytes(5), 200, "title set to bbbbb").await;
        let title = "title set to bbbbbbbbbbbbbbbb";
        expect(&router, "/title", bytes(16), 200, title).await;
        expect(&router, "/title", bytes(17), 413, TOO_LARGE).await;
        // /import is looser: 256 bytes, more than the router-wide limit.
        let lines = "line\n".repeat(20);
        expect(&router, "/import", lines, 201, "imported 20 lines").await;
        let full = "line\n".repeat(51) + "x";
        expect(&router, "/import", full, 201, "imported 52 lines").await;
        expect(&router, "/import", bytes(257), 413, TOO_LARGE).await;
        // The raw upload enforces its own 32 bytes with to_bytes.
        expect(&router, "/upload", bytes(0), 201, "uploaded 0 bytes").await;
        expect(&router, "/upload", bytes(32), 201, "uploaded 32 bytes").await;
        expect(&router, "/upload", bytes(33), 413, UPLOAD).await;
        expect(&router, "/upload", bytes(70_000), 413, UPLOAD).await;
    });
    println!("axum-body-limit: verified");
}
