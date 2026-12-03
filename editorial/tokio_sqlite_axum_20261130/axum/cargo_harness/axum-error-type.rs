//! Crabrix's own check of `axum-error-type` (cargo-harness-v1). The app
//! compiles it as `src/crabrix_check.rs` beside the learner's code and runs
//! it after the learner's `main`. It sends its own in-memory requests through
//! `tower::ServiceExt::oneshot`, calls `find` and the error's `IntoResponse`
//! directly, and trusts nothing that `main` printed. Macros are called by
//! their `::std` path, so a `macro_rules!` in the learner's file cannot
//! replace them.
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

async fn read(what: &str, response: ::axum::response::Response) -> Reply {
    let status = response.status().as_u16();
    let bytes = within(what, ::axum::body::to_bytes(response.into_body(), 1 << 20))
        .await
        .unwrap_or_else(|_| ::std::panic!("crabrix check: {what}: the body could not be read"));
    let body = ::std::string::String::from_utf8(bytes.to_vec())
        .unwrap_or_else(|_| ::std::panic!("crabrix check: {what}: the body is not UTF-8"));
    Reply { status, body }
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
    read(&what, response).await
}

fn same(what: &str, reply: &Reply, status: u16, body: &str) {
    ::std::assert!(
        reply.status == status && reply.body == body,
        "crabrix check: {what} answered {} {:?}, expected {status} {body:?}",
        reply.status,
        reply.body
    );
}

pub fn run() {
    const DIGIT: &str = "bad task id: invalid digit found in string";
    let checks: [(&str, u16, &str); 9] = [
        ("/tasks/1", 200, "task 1: write docs"),
        ("/tasks/2", 200, "task 2: fix login"),
        ("/tasks/3", 410, "task 3 was archived"),
        ("/tasks/4", 404, "task 4 not found"),
        ("/tasks/250", 404, "task 250 not found"),
        ("/tasks/0", 400, "bad task id: ids start at 1"),
        ("/tasks/x7", 400, DIGIT),
        ("/tasks/-4", 400, DIGIT),
        (
            "/tasks/99999999999",
            400,
            "bad task id: number too large to fit in target type",
        ),
    ];
    let router = app();
    block(async {
        for (uri, status, body) in checks {
            let reply = call(&router, uri).await;
            same(&::std::format!("GET {uri}"), &reply, status, body);
        }
        // Each variant answers with its own status, whoever returns it.
        let errors = [
            (ApiError::NotFound(12), 404, "task 12 not found"),
            (ApiError::Archived(5), 410, "task 5 was archived"),
            (
                ApiError::BadId(::std::string::String::from("odd")),
                400,
                "bad task id: odd",
            ),
        ];
        for (error, status, body) in errors {
            let what = ::std::format!("{error:?}.into_response()");
            let reply = read(&what, ::axum::response::IntoResponse::into_response(error)).await;
            same(&what, &reply, status, body);
        }
    });
    let found = [find(1), find(2), find(3), find(9)];
    ::std::assert!(
        ::std::matches!(
            found,
            [
                Ok("write docs"),
                Ok("fix login"),
                Err(ApiError::Archived(3)),
                Err(ApiError::NotFound(9))
            ]
        ),
        "crabrix check: find(1), find(2), find(3) and find(9) returned {found:?}"
    );
    println!("axum-error-type: verified");
}
