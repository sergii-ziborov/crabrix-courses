//! Crabrix's own check of `axum-crud-store` (cargo-harness-v1). The app
//! compiles it as `src/crabrix_check.rs` beside the learner's code and runs
//! it after the learner's `main`. It builds its own store, sends its own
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

async fn call(app: &::axum::Router, method: &str, uri: &str, body: &str) -> Reply {
    let what = ::std::format!("{method} {uri}");
    let request = ::axum::http::Request::builder()
        .method(method)
        .uri(uri)
        .body(::axum::body::Body::from(::std::string::String::from(body)))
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
    // (method, uri, body sent, status, location or "" for none, body)
    let script: [(&str, &str, &str, u16, &str, &str); 21] = [
        ("GET", "/notes", "", 200, "", ""),
        ("POST", "/notes", "alpha", 201, "/notes/1", "1"),
        ("POST", "/notes", " beta\n", 201, "/notes/2", "2"),
        ("POST", "/notes", "gamma", 201, "/notes/3", "3"),
        (
            "POST",
            "/notes",
            " alpha ",
            409,
            "",
            "a note titled alpha already exists",
        ),
        ("POST", "/notes", "\t", 400, "", "title must not be empty"),
        ("GET", "/notes", "", 200, "", "1: alpha\n2: beta\n3: gamma"),
        ("GET", "/notes/2", "", 200, "", "beta"),
        ("PUT", "/notes/2", "delta", 200, "", "updated note 2"),
        ("PUT", "/notes/2", " delta ", 200, "", "updated note 2"),
        (
            "PUT",
            "/notes/3",
            "delta",
            409,
            "",
            "a note titled delta already exists",
        ),
        ("PUT", "/notes/9", "omega", 404, "", "note 9 not found"),
        ("PUT", "/notes/1", "  ", 400, "", "title must not be empty"),
        ("DELETE", "/notes/3", "", 204, "", ""),
        ("DELETE", "/notes/3", "", 404, "", "note 3 not found"),
        ("GET", "/notes/3", "", 404, "", "note 3 not found"),
        // Ids are never reused, even after deletes.
        ("POST", "/notes", "epsilon", 201, "/notes/4", "4"),
        ("DELETE", "/notes/1", "", 204, "", ""),
        ("POST", "/notes", "zeta", 201, "/notes/5", "5"),
        ("POST", "/notes", "gamma", 201, "/notes/6", "6"),
        (
            "GET",
            "/notes",
            "",
            200,
            "",
            "2: delta\n4: epsilon\n5: zeta\n6: gamma",
        ),
    ];
    let store = Shared::default();
    let router = app(store.clone());
    block(async {
        for (step, (method, uri, sent, status, location, body)) in script.into_iter().enumerate() {
            let reply = call(&router, method, uri, sent).await;
            let found = match reply.headers.get("location") {
                Some(value) => value.to_str().unwrap_or("<not text>"),
                None => "",
            };
            ::std::assert!(
                reply.status == status && found == location && reply.body == body,
                "crabrix check: step {}: {method} {uri} with body {sent:?} answered {} {:?} with location {found:?}, expected {status} {body:?} with location {location:?}",
                step + 1,
                reply.status,
                reply.body
            );
        }
        let reply = call(&router, "PATCH", "/notes/2", "x").await;
        ::std::assert!(
            reply.status == 405,
            "crabrix check: PATCH /notes/2 answered {}, expected 405",
            reply.status
        );
        let reply = call(&router, "GET", "/notes/two", "").await;
        ::std::assert!(
            reply.status == 400,
            "crabrix check: GET /notes/two answered {}, expected 400",
            reply.status
        );
    });
    let store = store
        .lock()
        .unwrap_or_else(|_| ::std::panic!("crabrix check: the store lock is poisoned"));
    let notes: ::std::vec::Vec<(u32, &str)> = store
        .notes
        .iter()
        .map(|(id, title)| (*id, title.as_str()))
        .collect();
    ::std::assert!(
        notes == [(2, "delta"), (4, "epsilon"), (5, "zeta"), (6, "gamma")] && store.last_id == 6,
        "crabrix check: the store holds {notes:?} with last_id {}, expected notes 2, 4, 5 and 6 and last_id 6; refused writes change nothing",
        store.last_id
    );
    println!("axum-crud-store: verified");
}
