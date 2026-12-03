//! Crabrix's own check of `axum-raw-query` (cargo-harness-v1). The app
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

async fn call(app: &::axum::Router, uri: &str) -> Reply {
    let what = ::std::format!("GET {uri}");
    let request = ::axum::http::Request::builder()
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

pub fn run() {
    const ALL: &str = "write docs, fix login, café menu, plan sprint, ship release";
    const DONE: &str = "fix login, ship release";
    const LIMIT: &str = "limit must be a number from 1 to 20";
    let checks: [(&str, u16, &str); 23] = [
        ("/tasks", 200, ALL),
        ("/tasks?status=done", 200, DONE),
        ("/tasks?limit=2", 200, "write docs, fix login"),
        ("/tasks?limit=%32", 200, "write docs, fix login"),
        ("/tasks?limit=20", 200, ALL),
        ("/tasks?q=PLAN+Sprint", 200, "plan sprint"),
        ("/tasks?q=%43AF%c3%a9", 200, "café menu"),
        ("/tasks?status=open&q=s", 200, "write docs, plan sprint"),
        ("/tasks?&&status=done&&", 200, DONE),
        ("/tasks?q=zzz", 200, "no matching tasks"),
        ("/tasks?status=done&q=docs", 200, "no matching tasks"),
        ("/tasks?limit=21", 400, LIMIT),
        ("/tasks?limit=-1", 400, LIMIT),
        ("/tasks?limit=1&limit=1", 400, "repeated parameter limit"),
        (
            "/tasks?status=open&st%61tus=done",
            400,
            "repeated parameter status",
        ),
        ("/tasks?q=a&q=b", 400, "repeated parameter q"),
        ("/tasks?status=Open", 400, "status must be open or done"),
        ("/tasks?page=2", 400, "unknown parameter page"),
        ("/tasks?q=%E2%82", 400, "bad percent-encoding in q=%E2%82"),
        ("/tasks?q=%4", 400, "bad percent-encoding in q=%4"),
        ("/tasks?q=%G1", 400, "bad percent-encoding in q=%G1"),
        ("/tasks?limit", 400, "expected key=value, got limit"),
        ("/tasks?q=%20+%09", 400, "q must not be empty"),
    ];
    let router = app();
    block(async {
        for (uri, status, body) in checks {
            let reply = call(&router, uri).await;
            ::std::assert!(
                reply.status == status && reply.body == body,
                "crabrix check: GET {uri} answered {} {:?}, expected {status} {body:?}",
                reply.status,
                reply.body
            );
        }
    });
    println!("axum-raw-query: verified");
}
