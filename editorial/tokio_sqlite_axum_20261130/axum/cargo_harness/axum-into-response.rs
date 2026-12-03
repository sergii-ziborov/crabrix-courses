//! Crabrix's own check of `axum-into-response` (cargo-harness-v1). The app
//! compiles it as `src/crabrix_check.rs` beside the learner's code and runs
//! it after the learner's `main`. It sends its own in-memory requests through
//! `tower::ServiceExt::oneshot`, turns its own `TaskView` into a response and
//! trusts nothing that `main` printed. Macros are called by their `::std`
//! path, so a `macro_rules!` in the learner's file cannot replace them.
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
    /// The named header as text, or "" when it is absent.
    fn header(&self, name: &str) -> &str {
        match self.headers.get(name) {
            Some(value) => value.to_str().unwrap_or("<not text>"),
            None => "",
        }
    }
}

async fn read(what: &str, response: ::axum::response::Response) -> Reply {
    let (parts, body) = response.into_parts();
    let bytes = within(what, ::axum::body::to_bytes(body, 1 << 20))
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
    read(&what, response).await
}

/// Status, one header and the body of a reply, compared in one assertion.
fn same(what: &str, reply: &Reply, status: u16, name: &str, value: &str, body: &str) {
    let found = reply.header(name);
    ::std::assert!(
        reply.status == status && found == value && reply.body == body,
        "crabrix check: {what} answered {} with {name} {found:?} and body {:?}, expected {status} with {name} {value:?} and body {body:?}",
        reply.status,
        reply.body
    );
}

pub fn run() {
    const JSON: &str = "application/json";
    let router = app();
    block(async {
        let reply = call(&router, "GET", "/tasks/5").await;
        let five = r#"{"id":5,"title":"write docs"}"#;
        same("GET /tasks/5", &reply, 200, "content-type", JSON, five);
        same("GET /tasks/5", &reply, 200, "x-task-id", "5", five);
        let reply = call(&router, "GET", "/tasks/2").await;
        let two = r#"{"id":2,"title":"say \"hi\""}"#;
        same("GET /tasks/2", &reply, 200, "content-type", JSON, two);
        same("GET /tasks/2", &reply, 200, "x-task-id", "2", two);
        let reply = call(&router, "GET", "/tasks/4000000000").await;
        let large = r#"{"id":4000000000,"title":"write docs"}"#;
        same(
            "GET /tasks/4000000000",
            &reply,
            200,
            "x-task-id",
            "4000000000",
            large,
        );
        let reply = call(&router, "POST", "/tasks").await;
        same(
            "POST /tasks",
            &reply,
            201,
            "location",
            "/tasks/3",
            "created",
        );
        let reply = call(&router, "DELETE", "/tasks/8").await;
        same("DELETE /tasks/8", &reply, 204, "content-type", "", "");
        // A view the handlers never build: every special character must be
        // escaped by json_string inside the learner's IntoResponse impl.
        let view = TaskView {
            id: 77,
            title: ::std::string::String::from("a\\b \"c\"\nd\u{1}"),
        };
        let what = "TaskView { id: 77, .. }.into_response()";
        let reply = read(what, ::axum::response::IntoResponse::into_response(view)).await;
        let escaped = r#"{"id":77,"title":"a\\b \"c\"\nd\u0001"}"#;
        same(what, &reply, 200, "content-type", JSON, escaped);
        same(what, &reply, 200, "x-task-id", "77", escaped);
    });
    println!("axum-into-response: verified");
}
