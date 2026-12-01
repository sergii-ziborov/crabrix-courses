//! Lab: limit and offset pagination with validation, a total count and a
//! `link` header that points to the next page only when there is one.
use axum::{
    body::{to_bytes, Body},
    extract::{RawQuery, State},
    http::{header, HeaderValue, Request, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use std::sync::Arc;
use tokio::runtime::Builder;
use tower::ServiceExt;

const DEFAULT_LIMIT: u32 = 10;
const MAX_LIMIT: u32 = 50;

type Tasks = Arc<Vec<String>>;

#[derive(Debug, PartialEq)]
struct Page {
    limit: u32,
    offset: u32,
}

/// `limit=5&offset=10` as (key, value) pairs. Values here are plain
/// numbers, so no percent-decoding is needed.
fn pairs(raw: &str) -> impl Iterator<Item = (&str, &str)> {
    raw.split('&')
        .filter(|piece| !piece.is_empty())
        .map(|piece| piece.split_once('=').unwrap_or((piece, "")))
}

/// limit: 1 to MAX_LIMIT, default DEFAULT_LIMIT; offset: any u32,
/// default 0; any other key is an error.
fn page_params(raw: Option<&str>) -> Result<Page, String> {
    let mut page = Page {
        limit: DEFAULT_LIMIT,
        offset: 0,
    };
    for (key, value) in pairs(raw.unwrap_or("")) {
        match key {
            "limit" => {
                page.limit = value
                    .parse()
                    .ok()
                    .filter(|limit| (1..=MAX_LIMIT).contains(limit))
                    .ok_or(format!("limit must be 1 to {MAX_LIMIT}"))?;
            }
            "offset" => {
                page.offset = value
                    .parse()
                    .map_err(|_| "offset must be a whole number".to_owned())?;
            }
            _ => return Err(format!("unknown parameter {key}")),
        }
    }
    Ok(page)
}

/// The slice bounds for a page, clamped to `total`, and the offset of the
/// next page if any item follows this one. Never overflows or panics.
fn window(page: &Page, total: usize) -> (usize, usize, Option<usize>) {
    let start = (page.offset as usize).min(total);
    let end = start.saturating_add(page.limit as usize).min(total);
    let next = if start + page.limit as usize <= total {
        Some(end)
    } else {
        None
    };
    (start, end, next)
}

/// GET /tasks: 400 for bad parameters; otherwise one task per line,
/// `x-total-count`, and `link: </tasks?limit=L&offset=N>; rel="next"`
/// only when a next page exists.
async fn list(State(tasks): State<Tasks>, RawQuery(raw): RawQuery) -> Response {
    let page = match page_params(raw.as_deref()) {
        Ok(page) => page,
        Err(message) => return (StatusCode::BAD_REQUEST, message).into_response(),
    };
    let (start, end, next) = window(&page, tasks.len());
    let total = [("x-total-count", tasks.len().to_string())];
    let mut response = (total, tasks[start..end].join("\n")).into_response();
    if let Some(next) = next {
        let link = format!("</tasks?limit={}&offset={next}>; rel=\"next\"", page.limit);
        let value = HeaderValue::from_str(&link).unwrap();
        response.headers_mut().insert(header::LINK, value);
    }
    response
}

fn app(tasks: Tasks) -> Router {
    Router::new().route("/tasks", get(list)).with_state(tasks)
}

fn sample() -> Tasks {
    Arc::new((1..=23).map(|n| format!("task {n}")).collect())
}

#[derive(Debug, PartialEq)]
struct Answer {
    status: u16,
    total: String,
    link: String,
    body: String,
}

async fn send(app: &Router, uri: &str) -> Answer {
    let request = Request::builder().uri(uri).body(Body::empty()).unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let text = |name: &str| {
        response
            .headers()
            .get(name)
            .map(|value| value.to_str().unwrap().to_owned())
            .unwrap_or_default()
    };
    let (total, link) = (text("x-total-count"), text("link"));
    let status = response.status().as_u16();
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    let body = String::from_utf8(bytes.to_vec()).unwrap();
    Answer {
        status,
        total,
        link,
        body,
    }
}

/// The target of a `link: <URI>; rel="next"` header, if there is one.
fn next_uri(link: &str) -> Option<&str> {
    link.strip_prefix('<')?
        .split_once(">; rel=\"next\"")
        .map(|(uri, _)| uri)
}

/// "task 3\ntask 4" for tasks 3 to 4.
fn titles(first: u32, last: u32) -> String {
    let lines: Vec<String> = (first..=last).map(|n| format!("task {n}")).collect();
    lines.join("\n")
}

fn run<F: std::future::Future>(future: F) -> F::Output {
    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(future)
}

fn main() {
    run(async {
        let app = app(sample());
        let pages = [
            (
                "/tasks",
                titles(1, 10),
                "</tasks?limit=10&offset=10>; rel=\"next\"",
            ),
            (
                "/tasks?limit=10&offset=10",
                titles(11, 20),
                "</tasks?limit=10&offset=20>; rel=\"next\"",
            ),
            ("/tasks?offset=20&limit=10", titles(21, 23), ""),
            ("/tasks?limit=3&offset=20", titles(21, 23), ""),
            (
                "/tasks?limit=3&offset=19",
                titles(20, 22),
                "</tasks?limit=3&offset=22>; rel=\"next\"",
            ),
            ("/tasks?offset=23", String::new(), ""),
            ("/tasks?offset=4294967295&limit=50", String::new(), ""),
        ];
        for (uri, body, link) in pages {
            let answer = send(&app, uri).await;
            let expected = Answer {
                status: 200,
                total: "23".to_owned(),
                link: link.to_owned(),
                body,
            };
            assert_eq!(answer, expected, "GET {uri}");
            println!(
                "GET {uri} -> {} lines, next {:?}",
                answer.body.lines().count(),
                next_uri(&answer.link)
            );
        }
        let invalid = [
            ("/tasks?limit=0", "limit must be 1 to 50"),
            ("/tasks?limit=51", "limit must be 1 to 50"),
            ("/tasks?limit=-1", "limit must be 1 to 50"),
            ("/tasks?offset=x", "offset must be a whole number"),
            ("/tasks?page=2", "unknown parameter page"),
        ];
        for (uri, message) in invalid {
            let answer = send(&app, uri).await;
            assert_eq!(
                (answer.status, answer.body.as_str()),
                (400, message),
                "GET {uri}"
            );
            println!("GET {uri} -> 400 {message}");
        }
        let mut uri = "/tasks?limit=7".to_owned();
        let mut seen = Vec::new();
        for _ in 0..10 {
            let answer = send(&app, &uri).await;
            seen.extend(answer.body.lines().map(str::to_owned));
            match next_uri(&answer.link) {
                Some(next) => uri = next.to_owned(),
                None => break,
            }
        }
        assert_eq!(
            seen.join("\n"),
            titles(1, 23),
            "following next links visits every task once"
        );
        println!("followed next links through {} tasks", seen.len());
    });
    println!("axum-pagination: all checks passed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_page_that_ends_exactly_at_the_total_has_no_next_link() {
        let page = Page {
            limit: 3,
            offset: 20,
        };
        assert_eq!(window(&page, 23), (20, 23, None));
    }

    #[test]
    fn a_huge_offset_is_an_empty_page_not_a_panic() {
        let page = Page {
            limit: MAX_LIMIT,
            offset: u32::MAX,
        };
        assert_eq!(window(&page, 23), (23, 23, None));
    }

    #[test]
    fn invalid_limits_are_400() {
        let answer = run(send(&app(sample()), "/tasks?limit=500"));
        assert_eq!(
            (answer.status, answer.body.as_str()),
            (400, "limit must be 1 to 50")
        );
    }
}
