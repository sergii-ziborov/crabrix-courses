//! Crabrix's own check of `axum-custom-extractor` (cargo-harness-v1). The app
//! compiles it as `src/crabrix_check.rs` beside the learner's code and runs
//! it after the learner's `main`. It builds its own key table, sends its own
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
    headers: ::axum::http::HeaderMap,
    body: ::std::string::String,
}

async fn call(app: &::axum::Router, method: &str, uri: &str, auth: Option<&str>) -> Reply {
    let what = ::std::format!("{method} {uri} with authorization {auth:?}");
    let mut request = ::axum::http::Request::builder().method(method).uri(uri);
    if let Some(auth) = auth {
        request = request.header("authorization", auth);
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

/// A key table the learner's code has never seen.
fn check_state() -> AppState {
    let mut keys = ::std::collections::HashMap::new();
    let zed = Caller {
        name: ::std::string::String::from("zed"),
        admin: true,
    };
    let amy = Caller {
        name: ::std::string::String::from("amy"),
        admin: false,
    };
    keys.insert(::std::string::String::from("tok-zed-41"), zed);
    keys.insert(::std::string::String::from("tok-amy-17"), amy);
    AppState {
        keys: ::std::sync::Arc::new(keys),
    }
}

pub fn run() {
    const MISSING: &str = "missing API key";
    const MALFORMED: &str = "authorization must be: Bearer KEY";
    const UNKNOWN: &str = "unknown API key";
    const ZED: Option<&str> = Some("Bearer tok-zed-41");
    const AMY: Option<&str> = Some("Bearer tok-amy-17");
    const NOPE: Option<&str> = Some("Bearer key-ann");
    let checks: [(&str, &str, Option<&str>, u16, &str); 19] = [
        ("GET", "/me", None, 401, MISSING),
        ("GET", "/me", Some("Basic emVkOnB3"), 400, MALFORMED),
        ("GET", "/me", Some("Bearer"), 400, MALFORMED),
        ("GET", "/me", Some("Bearer "), 400, MALFORMED),
        ("GET", "/me", Some("Token tok-zed-41"), 400, MALFORMED),
        ("GET", "/me", NOPE, 401, UNKNOWN),
        ("GET", "/me", ZED, 200, "zed (admin)"),
        ("GET", "/me", AMY, 200, "amy"),
        ("GET", "/me", Some("BEARER tok-amy-17"), 200, "amy"),
        (
            "GET",
            "/me",
            Some("bearer  tok-zed-41 "),
            200,
            "zed (admin)",
        ),
        (
            "DELETE",
            "/tasks/12",
            AMY,
            403,
            "only admins may delete task 12",
        ),
        ("DELETE", "/tasks/12", ZED, 204, ""),
        ("DELETE", "/tasks/12", NOPE, 401, UNKNOWN),
        ("DELETE", "/tasks/xyz", None, 401, MISSING),
        ("GET", "/hello", None, 200, "hello, guest"),
        ("GET", "/hello", AMY, 200, "hello, amy"),
        ("GET", "/hello", ZED, 200, "hello, zed"),
        ("GET", "/hello", NOPE, 401, UNKNOWN),
        ("GET", "/hello", Some("Basic emVkOnB3"), 400, MALFORMED),
    ];
    let router = app(check_state());
    block(async {
        for (method, uri, auth, status, body) in checks {
            let reply = call(&router, method, uri, auth).await;
            ::std::assert!(
                reply.status == status && reply.body == body,
                "crabrix check: {method} {uri} with authorization {auth:?} answered {} {:?}, expected {status} {body:?}",
                reply.status,
                reply.body
            );
            let challenge = match reply.headers.get("www-authenticate") {
                Some(value) => value.to_str().unwrap_or("<not text>"),
                None => "",
            };
            let wanted = if status == 401 { "Bearer" } else { "" };
            ::std::assert!(
                challenge == wanted,
                "crabrix check: {method} {uri} with authorization {auth:?} has www-authenticate {challenge:?}, expected {wanted:?}"
            );
        }
        // The extractor runs before the handler: a known admin with an id
        // that is not a number reaches the Path rejection, not the handler.
        let reply = call(&router, "DELETE", "/tasks/xyz", ZED).await;
        ::std::assert!(
            reply.status == 400,
            "crabrix check: DELETE /tasks/xyz as an admin answered {}, expected the Path rejection 400",
            reply.status
        );
    });
    println!("axum-custom-extractor: verified");
}
