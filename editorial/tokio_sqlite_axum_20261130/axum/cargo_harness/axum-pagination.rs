//! Crabrix's own check of `axum-pagination` (cargo-harness-v1). The app
//! compiles it as `src/crabrix_check.rs` beside the learner's code and runs
//! it after the learner's `main`. It pages through its own list of 37 items
//! with in-memory requests sent through `tower::ServiceExt::oneshot` and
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

/// "item 3\nitem 4" for items 3 to 4; empty when first > last.
fn items(first: u32, last: u32) -> ::std::string::String {
    let lines: ::std::vec::Vec<::std::string::String> =
        (first..=last).map(|n| ::std::format!("item {n}")).collect();
    lines.join("\n")
}

fn next(limit: u32, offset: u32) -> ::std::string::String {
    ::std::format!("</tasks?limit={limit}&offset={offset}>; rel=\"next\"")
}

async fn page(app: &::axum::Router, uri: &str, total: &str, body: &str, link: &str) {
    let reply = call(app, uri).await;
    let (found_total, found_link) = (reply.header("x-total-count"), reply.header("link"));
    ::std::assert!(
        reply.status == 200 && reply.body == body && found_total == total && found_link == link,
        "crabrix check: GET {uri} answered {} with x-total-count {found_total:?}, link {found_link:?} and body {:?}, expected 200 with x-total-count {total:?}, link {link:?} and body {body:?}",
        reply.status,
        reply.body
    );
}

pub fn run() {
    let list: Tasks = ::std::sync::Arc::new((1..=37).map(|n| ::std::format!("item {n}")).collect());
    let router = app(list);
    let empty = app(::std::sync::Arc::new(::std::vec::Vec::new()));
    let invalid: [(&str, &str); 9] = [
        ("/tasks?limit=0", "limit must be 1 to 50"),
        ("/tasks?limit=51", "limit must be 1 to 50"),
        ("/tasks?limit=", "limit must be 1 to 50"),
        ("/tasks?limit", "limit must be 1 to 50"),
        ("/tasks?limit=ten", "limit must be 1 to 50"),
        ("/tasks?offset=-3", "offset must be a whole number"),
        ("/tasks?offset=4294967296", "offset must be a whole number"),
        ("/tasks?offset=1.5", "offset must be a whole number"),
        ("/tasks?sort=asc", "unknown parameter sort"),
    ];
    block(async {
        page(&router, "/tasks", "37", &items(1, 10), &next(10, 10)).await;
        page(
            &router,
            "/tasks?offset=5",
            "37",
            &items(6, 15),
            &next(10, 15),
        )
        .await;
        page(&router, "/tasks?limit=1", "37", &items(1, 1), &next(1, 1)).await;
        page(&router, "/tasks?limit=50", "37", &items(1, 37), "").await;
        // A page that ends exactly at the total has no next link.
        page(&router, "/tasks?limit=37", "37", &items(1, 37), "").await;
        page(
            &router,
            "/tasks?limit=36",
            "37",
            &items(1, 36),
            &next(36, 36),
        )
        .await;
        page(
            &router,
            "/tasks?offset=30&limit=7",
            "37",
            &items(31, 37),
            "",
        )
        .await;
        page(
            &router,
            "/tasks?limit=7&offset=29",
            "37",
            &items(30, 36),
            &next(7, 36),
        )
        .await;
        page(
            &router,
            "/tasks?offset=36&limit=1",
            "37",
            &items(37, 37),
            "",
        )
        .await;
        page(&router, "/tasks?offset=37", "37", "", "").await;
        page(&router, "/tasks?offset=4294967295&limit=50", "37", "", "").await;
        page(&empty, "/tasks", "0", "", "").await;
        for (uri, message) in invalid {
            let reply = call(&router, uri).await;
            ::std::assert!(
                reply.status == 400 && reply.body == message,
                "crabrix check: GET {uri} answered {} {:?}, expected 400 {message:?}",
                reply.status,
                reply.body
            );
        }
        // Following next links from limit 8 visits every item once, in order.
        let mut uri = ::std::string::String::from("/tasks?limit=8");
        let mut seen: ::std::vec::Vec<::std::string::String> = ::std::vec::Vec::new();
        let mut pages = 0;
        loop {
            pages += 1;
            ::std::assert!(
                pages <= 6,
                "crabrix check: next links from /tasks?limit=8 did not end after 5 pages"
            );
            let reply = call(&router, &uri).await;
            seen.extend(reply.body.lines().map(::std::string::String::from));
            let link = reply.header("link");
            match link
                .strip_prefix('<')
                .and_then(|rest| rest.split_once(">; rel=\"next\""))
            {
                Some((target, _)) => uri = ::std::string::String::from(target),
                None => break,
            }
        }
        let walked = seen.join("\n");
        ::std::assert!(
            walked == items(1, 37) && pages == 5,
            "crabrix check: following next links from /tasks?limit=8 took {pages} pages and saw {} lines, expected 5 pages and items 1 to 37 once each",
            seen.len()
        );
    });
    println!("axum-pagination: verified");
}
