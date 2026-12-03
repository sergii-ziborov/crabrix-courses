//! Crabrix's own check of `axum-request-id` (cargo-harness-v1). The app
//! compiles it as `src/crabrix_check.rs` beside the learner's code and runs
//! it after the learner's `main`. It builds its own telemetry, sends its own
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

async fn call(app: &::axum::Router, uri: &str, id: Option<&str>) -> Reply {
    let what = ::std::format!("GET {uri} with x-request-id {id:?}");
    let mut request = ::axum::http::Request::builder().uri(uri);
    if let Some(id) = id {
        request = request.header("x-request-id", id);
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

fn log_of(telemetry: &Telemetry) -> ::std::vec::Vec<::std::string::String> {
    telemetry
        .log
        .lock()
        .unwrap_or_else(|_| ::std::panic!("crabrix check: the access log lock is poisoned"))
        .clone()
}

pub fn run() {
    let longest = "a".repeat(32);
    let too_long = "a".repeat(33);
    let page_body = |task: &str, id: &str| ::std::format!("task {task} (request {id})");
    // (uri, incoming id, status, echoed id, body or "" to check the status only)
    let checks: [(&str, Option<&str>, u16, &str, ::std::string::String); 8] = [
        ("/tasks/3", None, 200, "req-1", page_body("3", "req-1")),
        (
            "/tasks/4",
            Some("client-XYZ-9"),
            200,
            "client-XYZ-9",
            page_body("4", "client-XYZ-9"),
        ),
        (
            "/tasks/5",
            Some("bad_id"),
            200,
            "req-2",
            page_body("5", "req-2"),
        ),
        (
            "/tasks/6",
            Some(longest.as_str()),
            200,
            longest.as_str(),
            page_body("6", &longest),
        ),
        (
            "/tasks/7",
            Some(too_long.as_str()),
            200,
            "req-3",
            page_body("7", "req-3"),
        ),
        ("/tasks/8", Some(""), 200, "req-4", page_body("8", "req-4")),
        (
            "/tasks/nope",
            None,
            400,
            "req-5",
            ::std::string::String::new(),
        ),
        (
            "/gone",
            None,
            404,
            "req-6",
            ::std::string::String::from("no such page"),
        ),
    ];
    let telemetry = Telemetry::default();
    let fresh = Telemetry::default();
    let router = app(telemetry.clone());
    let other = app(fresh.clone());
    block(async {
        for (uri, sent, status, echoed, body) in &checks {
            let reply = call(&router, uri, *sent).await;
            let found = match reply.headers.get("x-request-id") {
                Some(value) => value.to_str().unwrap_or("<not text>"),
                None => "",
            };
            ::std::assert!(
                reply.status == *status && found == *echoed && (body.is_empty() || reply.body == *body),
                "crabrix check: GET {uri} with x-request-id {sent:?} answered {} with x-request-id {found:?} and body {:?}, expected {status} with x-request-id {echoed:?} and body {body:?}",
                reply.status,
                reply.body
            );
        }
        // A second app with its own telemetry issues its own ids.
        let reply = call(&other, "/tasks/1", None).await;
        ::std::assert!(
            reply.status == 200 && reply.body == "task 1 (request req-1)",
            "crabrix check: a second app with fresh telemetry answered {} {:?}, expected 200 \"task 1 (request req-1)\"",
            reply.status,
            reply.body
        );
    });
    let log = log_of(&telemetry);
    let longest_line = ::std::format!("GET /tasks/6 200 id={longest}");
    let expected = [
        "GET /tasks/3 200 id=req-1",
        "GET /tasks/4 200 id=client-XYZ-9",
        "GET /tasks/5 200 id=req-2",
        longest_line.as_str(),
        "GET /tasks/7 200 id=req-3",
        "GET /tasks/8 200 id=req-4",
        "GET /tasks/nope 400 id=req-5",
        "GET /gone 404 id=req-6",
    ];
    ::std::assert!(
        log == expected,
        "crabrix check: the access log is {log:?}, expected one line per request with its id: {expected:?}"
    );
    let other_log = log_of(&fresh);
    ::std::assert!(
        other_log == ["GET /tasks/1 200 id=req-1"],
        "crabrix check: the second app's access log is {other_log:?}, expected [\"GET /tasks/1 200 id=req-1\"]"
    );
    let issued = telemetry.issued.load(::std::sync::atomic::Ordering::SeqCst);
    ::std::assert!(
        issued == 6,
        "crabrix check: {issued} ids were issued, expected 6; client ids that are kept use no number"
    );
    println!("axum-request-id: verified");
}
