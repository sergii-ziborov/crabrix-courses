//! Crabrix's own check of `axum-methods-fallback` (cargo-harness-v1). The app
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
    headers: ::axum::http::HeaderMap,
    body: ::std::string::String,
}

impl Reply {
    /// The methods of the `allow` header, sorted, so the order of chaining
    /// does not matter.
    fn allowed(&self) -> ::std::vec::Vec<&str> {
        let mut methods: ::std::vec::Vec<&str> = match self.headers.get("allow") {
            Some(value) => value
                .to_str()
                .unwrap_or("<not text>")
                .split(',')
                .map(str::trim)
                .collect(),
            None => ::std::vec::Vec::new(),
        };
        methods.sort_unstable();
        methods
    }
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
    let (parts, body) = response.into_parts();
    let bytes = within(&what, ::axum::body::to_bytes(body, 1 << 20))
        .await
        .unwrap_or_else(|_| ::std::panic!("crabrix check: {what}: the body could not be read"));
    let body = ::std::string::String::from_utf8(bytes.to_vec())
        .unwrap_or_else(|_| ::std::panic!("crabrix check: {what}: the body is not UTF-8"));
    Reply {
        status: parts.status.as_u16(),
        headers: parts.headers,
        body,
    }
}

async fn expect(
    app: &::axum::Router,
    method: &str,
    uri: &str,
    status: u16,
    allow: &[&str],
    body: &str,
) {
    let reply = call(app, method, uri).await;
    ::std::assert!(
        reply.status == status && reply.body == body,
        "crabrix check: {method} {uri} answered {} {:?}, expected {status} {body:?}",
        reply.status,
        reply.body
    );
    let allowed = reply.allowed();
    ::std::assert!(
        allowed == allow,
        "crabrix check: {method} {uri} has allow {allowed:?}, expected {allow:?}"
    );
}

pub fn run() {
    let router = app();
    block(async {
        expect(&router, "GET", "/tasks", 200, &[], "no tasks yet").await;
        expect(&router, "POST", "/tasks", 201, &[], "created").await;
        expect(&router, "POST", "/tasks", 201, &[], "created").await;
        expect(
            &router,
            "DELETE",
            "/tasks",
            405,
            &["GET", "HEAD", "POST"],
            "",
        )
        .await;
        expect(&router, "PUT", "/tasks", 405, &["GET", "HEAD", "POST"], "").await;
        expect(&router, "PUT", "/health", 405, &["GET", "HEAD"], "").await;
        expect(&router, "GET", "/health", 200, &[], "ok").await;
        let missing = "no route for GET /nope/deeper";
        expect(&router, "GET", "/nope/deeper", 404, &[], missing).await;
        expect(
            &router,
            "PATCH",
            "/x?y=2",
            404,
            &[],
            "no route for PATCH /x",
        )
        .await;
        let task = "no route for DELETE /tasks/7";
        expect(&router, "DELETE", "/tasks/7?force=true", 404, &[], task).await;
    });
    println!("axum-methods-fallback: verified");
}
