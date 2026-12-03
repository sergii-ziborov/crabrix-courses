//! Crabrix's own check of `axum-content-types` (cargo-harness-v1). The app
//! compiles it as `src/crabrix_check.rs` beside the learner's code and runs
//! it after the learner's `main`. It seeds its own notes, sends its own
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

impl Reply {
    /// The named header as text, or "" when it is absent.
    fn header(&self, name: &str) -> &str {
        match self.headers.get(name) {
            Some(value) => value.to_str().unwrap_or("<not text>"),
            None => "",
        }
    }
}

async fn call(
    app: &::axum::Router,
    method: &str,
    uri: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> Reply {
    let what = ::std::format!("{method} {uri} with {headers:?}");
    let mut request = ::axum::http::Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let request = request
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
    const PLAIN: &str = "text/plain; charset=utf-8";
    const CSV: &str = "text/csv; charset=utf-8";
    const JSON: &str = "application/json";
    const REFUSED: &str = "send the note as text/plain";
    const AVAILABLE: &str = "available: text/plain, application/json, text/csv";
    let seeded = ["alpha", "say \"hi\", then go", "back\\slash"];
    let notes: Notes = ::std::sync::Arc::new(::std::sync::Mutex::new(
        seeded
            .iter()
            .map(|note| ::std::string::String::from(*note))
            .collect(),
    ));
    let router = app(notes.clone());
    // (content-type or "" for none, body, status, answer)
    let posts: [(&str, &str, u16, &str); 8] = [
        ("text/plain", "  feed cat \n", 201, "note 4"),
        ("TEXT/PLAIN;charset=UTF-8", "buy bread", 201, "note 5"),
        ("text/plain ; format=flowed", "call Bo", 201, "note 6"),
        ("text/plainish", "no", 415, REFUSED),
        ("application/json", "{\"text\":\"no\"}", 415, REFUSED),
        ("text/html", "<p>no</p>", 415, REFUSED),
        ("", "no header", 415, REFUSED),
        ("text", "no", 415, REFUSED),
    ];
    // (uri, accept or "" for none, status, content-type or "" to skip, body)
    let gets: [(&str, &str, u16, &str, &str); 13] = [
        ("/notes/1", "", 200, PLAIN, "alpha"),
        ("/notes/1", "*/*", 200, PLAIN, "alpha"),
        ("/notes/4", "text/*", 200, PLAIN, "feed cat"),
        (
            "/notes/2",
            "application/json",
            200,
            JSON,
            r#"{"id":2,"text":"say \"hi\", then go"}"#,
        ),
        (
            "/notes/3",
            "application/json",
            200,
            JSON,
            r#"{"id":3,"text":"back\\slash"}"#,
        ),
        (
            "/notes/2",
            "text/csv",
            200,
            CSV,
            "id,text\r\n2,\"say \"\"hi\"\", then go\"\r\n",
        ),
        (
            "/notes/6",
            "TEXT/CSV;q=0.8",
            200,
            CSV,
            "id,text\r\n6,call Bo\r\n",
        ),
        (
            "/notes/1",
            "image/png, application/json;q=0.5",
            200,
            JSON,
            r#"{"id":1,"text":"alpha"}"#,
        ),
        (
            "/notes/5",
            "text/csv, application/json",
            200,
            CSV,
            "id,text\r\n5,buy bread\r\n",
        ),
        ("/notes/1", "image/png", 406, "", AVAILABLE),
        ("/notes/1", "text/html,application/xml", 406, "", AVAILABLE),
        ("/notes/0", "", 404, "", "note 0 not found"),
        ("/notes/7", "", 404, "", "note 7 not found"),
    ];
    block(async {
        for (content_type, body, status, answer) in posts {
            let headers: &[(&str, &str)] = if content_type.is_empty() {
                &[]
            } else {
                &[("content-type", content_type)]
            };
            let reply = call(&router, "POST", "/notes", headers, body).await;
            ::std::assert!(
                reply.status == status && reply.body == answer,
                "crabrix check: POST /notes with content-type {content_type:?} answered {} {:?}, expected {status} {answer:?}",
                reply.status,
                reply.body
            );
        }
        for (uri, accept, status, content_type, body) in gets {
            let headers: &[(&str, &str)] = if accept.is_empty() {
                &[]
            } else {
                &[("accept", accept)]
            };
            let reply = call(&router, "GET", uri, headers, "").await;
            let (found, vary) = (reply.header("content-type"), reply.header("vary"));
            ::std::assert!(
                reply.status == status
                    && reply.body == body
                    && vary == "accept"
                    && (content_type.is_empty() || found == content_type),
                "crabrix check: GET {uri} with accept {accept:?} answered {} with content-type {found:?}, vary {vary:?} and body {:?}, expected {status} with content-type {content_type:?}, vary \"accept\" and body {body:?}",
                reply.status,
                reply.body
            );
        }
    });
    let stored = notes
        .lock()
        .unwrap_or_else(|_| ::std::panic!("crabrix check: the notes lock is poisoned"))
        .clone();
    let expected = [
        "alpha",
        "say \"hi\", then go",
        "back\\slash",
        "feed cat",
        "buy bread",
        "call Bo",
    ];
    ::std::assert!(
        stored == expected,
        "crabrix check: the notes are {stored:?}; only the three text/plain posts are stored, trimmed"
    );
    println!("axum-content-types: verified");
}
