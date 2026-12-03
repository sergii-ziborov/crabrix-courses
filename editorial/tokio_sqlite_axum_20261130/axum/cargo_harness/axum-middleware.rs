//! Crabrix's own check of `axum-middleware` (cargo-harness-v1). The app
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

async fn call(app: &::axum::Router, uri: &str, token: Option<&str>) -> Reply {
    let what = ::std::format!("GET {uri} with authorization {token:?}");
    let mut request = ::axum::http::Request::builder().uri(uri);
    if let Some(token) = token {
        request = request.header("authorization", token);
    }
    let request = request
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

pub fn run() {
    const DENIED: &str = "missing or wrong token";
    const GOOD: Option<&str> = Some("Bearer lab-token");
    let checks: [(&str, Option<&str>, u16, &str); 12] = [
        ("/public", None, 200, "public page"),
        // Only the admin routes are guarded: a bad token on /public is ignored.
        ("/public", Some("Bearer nope"), 200, "public page"),
        ("/admin/stats", None, 401, DENIED),
        ("/admin/stats", Some("Bearer guess"), 401, DENIED),
        ("/admin/stats", Some("lab-token"), 401, DENIED),
        ("/admin/stats", Some("Bearer lab-tokens"), 401, DENIED),
        ("/admin/stats", Some("Basic lab-token"), 401, DENIED),
        ("/admin/stats", GOOD, 200, "3 tasks"),
        // route_layer guards matched routes only; unknown admin paths are 404.
        ("/admin/other", None, 404, "no such page"),
        ("/admin/other", GOOD, 404, "no such page"),
        ("/nowhere", None, 404, "no such page"),
        ("/nowhere", Some("Bearer nope"), 404, "no such page"),
    ];
    let router = app();
    block(async {
        for (uri, token, status, body) in checks {
            let reply = call(&router, uri, token).await;
            let stamp = match reply.headers.get("x-served-by") {
                Some(value) => value.to_str().unwrap_or("<not text>"),
                None => "",
            };
            ::std::assert!(
                reply.status == status && reply.body == body && stamp == "crabrix-lab",
                "crabrix check: GET {uri} with authorization {token:?} answered {} {:?} with x-served-by {stamp:?}, expected {status} {body:?} with x-served-by \"crabrix-lab\"",
                reply.status,
                reply.body
            );
        }
    });
    println!("axum-middleware: verified");
}
