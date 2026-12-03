//! Lab: parse and validate a raw query string by hand, and answer 400 with a
//! precise message for every malformed request.
use axum::{
    body::{to_bytes, Body},
    extract::RawQuery,
    http::{Request, StatusCode},
    routing::get,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

/// (title, done)
const TASKS: [(&str, bool); 5] = [
    ("write docs", false),
    ("fix login", true),
    ("café menu", false),
    ("plan sprint", false),
    ("ship release", true),
];

#[derive(Debug, PartialEq)]
struct Filter {
    /// Some(true) keeps done tasks, Some(false) open ones, None both.
    done: Option<bool>,
    /// Lowercase text the title must contain.
    text: Option<String>,
    limit: usize,
}

impl Filter {
    fn keeps(&self, title: &str, done: bool) -> bool {
        self.done.map_or(true, |wanted| wanted == done)
            && self
                .text
                .as_ref()
                .map_or(true, |text| title.contains(text.as_str()))
    }
}

/// Decodes one query component: `+` is a space and `%XX` is one byte.
/// None for a broken escape or for bytes that are not UTF-8.
fn decode(component: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut input = component.bytes();
    while let Some(byte) = input.next() {
        match byte {
            b'+' => bytes.push(b' '),
            b'%' => {
                let high = (input.next()? as char).to_digit(16)?;
                let low = (input.next()? as char).to_digit(16)?;
                bytes.push((high * 16 + low) as u8);
            }
            other => bytes.push(other),
        }
    }
    String::from_utf8(bytes).ok()
}

/// Turns `status=open&q=docs&limit=2` into a Filter. Rules: empty pieces
/// are skipped; every piece is key=value; keys may appear once; status is
/// open or done; q is non-blank; limit is 1 to 20 (default 10).
fn parse_filter(raw: Option<&str>) -> Result<Filter, String> {
    let mut filter = Filter {
        done: None,
        text: None,
        limit: 10,
    };
    let mut seen = Vec::new();
    for piece in raw
        .unwrap_or("")
        .split('&')
        .filter(|piece| !piece.is_empty())
    {
        let Some((raw_key, raw_value)) = piece.split_once('=') else {
            return Err(format!("expected key=value, got {piece}"));
        };
        let (Some(key), Some(value)) = (decode(raw_key), decode(raw_value)) else {
            return Err(format!("bad percent-encoding in {piece}"));
        };
        if seen.contains(&key) {
            return Err(format!("repeated parameter {key}"));
        }
        match key.as_str() {
            "status" => {
                filter.done = match value.as_str() {
                    "open" => Some(false),
                    "done" => Some(true),
                    _ => return Err("status must be open or done".to_owned()),
                }
            }
            "q" => {
                let text = value.trim().to_lowercase();
                if text.is_empty() {
                    return Err("q must not be empty".to_owned());
                }
                filter.text = Some(text);
            }
            "limit" => {
                filter.limit = value
                    .parse()
                    .ok()
                    .filter(|limit| (1..=20).contains(limit))
                    .ok_or("limit must be a number from 1 to 20")?;
            }
            _ => return Err(format!("unknown parameter {key}")),
        }
        seen.push(key);
    }
    Ok(filter)
}

/// GET /tasks: 200 with matching titles, or 400 with the parse error.
async fn search(RawQuery(raw): RawQuery) -> Result<String, (StatusCode, String)> {
    let filter =
        parse_filter(raw.as_deref()).map_err(|message| (StatusCode::BAD_REQUEST, message))?;
    let found: Vec<&str> = TASKS
        .iter()
        .filter(|(title, done)| filter.keeps(title, *done))
        .map(|(title, _)| *title)
        .take(filter.limit)
        .collect();
    if found.is_empty() {
        return Ok("no matching tasks".to_owned());
    }
    Ok(found.join(", "))
}

fn app() -> Router {
    Router::new().route("/tasks", get(search))
}

async fn send(app: &Router, uri: &str) -> (StatusCode, String) {
    let request = Request::builder().uri(uri).body(Body::empty()).unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

fn run<F: std::future::Future>(future: F) -> F::Output {
    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(future)
}

fn main() {
    const ALL: &str = "write docs, fix login, café menu, plan sprint, ship release";
    const OPEN: &str = "write docs, café menu, plan sprint";
    const LIMIT: &str = "limit must be a number from 1 to 20";
    run(async {
        let app = app();
        let checks = [
            ("/tasks", StatusCode::OK, ALL),
            ("/tasks?status=open", StatusCode::OK, OPEN),
            ("/tasks?status=done&limit=1", StatusCode::OK, "fix login"),
            ("/tasks?limit=1&status=done", StatusCode::OK, "fix login"),
            ("/tasks?q=Write+DOCS", StatusCode::OK, "write docs"),
            ("/tasks?q=caf%C3%A9", StatusCode::OK, "café menu"),
            ("/tasks?status=open&", StatusCode::OK, OPEN),
            ("/tasks?q=zebra", StatusCode::OK, "no matching tasks"),
            (
                "/tasks?status=closed",
                StatusCode::BAD_REQUEST,
                "status must be open or done",
            ),
            ("/tasks?limit=0", StatusCode::BAD_REQUEST, LIMIT),
            ("/tasks?limit=ten", StatusCode::BAD_REQUEST, LIMIT),
            (
                "/tasks?status=open&status=done",
                StatusCode::BAD_REQUEST,
                "repeated parameter status",
            ),
            (
                "/tasks?colour=red",
                StatusCode::BAD_REQUEST,
                "unknown parameter colour",
            ),
            (
                "/tasks?q=%ZZ",
                StatusCode::BAD_REQUEST,
                "bad percent-encoding in q=%ZZ",
            ),
            (
                "/tasks?q=%FF",
                StatusCode::BAD_REQUEST,
                "bad percent-encoding in q=%FF",
            ),
            (
                "/tasks?status",
                StatusCode::BAD_REQUEST,
                "expected key=value, got status",
            ),
            ("/tasks?q=+", StatusCode::BAD_REQUEST, "q must not be empty"),
        ];
        for (uri, status, body) in checks {
            let actual = send(&app, uri).await;
            assert_eq!(actual, (status, body.to_owned()), "GET {uri}");
            println!("GET {uri} -> {} {}", actual.0, actual.1);
        }
    });
    println!("axum-raw-query: all checks passed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_apply_without_a_query() {
        let expected = Filter {
            done: None,
            text: None,
            limit: 10,
        };
        assert_eq!(parse_filter(None), Ok(expected));
    }

    #[test]
    fn repeated_parameters_are_rejected() {
        assert_eq!(
            run(send(&app(), "/tasks?limit=2&limit=3")),
            (
                StatusCode::BAD_REQUEST,
                "repeated parameter limit".to_owned()
            )
        );
    }

    #[test]
    fn escaped_keys_count_as_the_same_key() {
        assert_eq!(
            parse_filter(Some("status=open&st%61tus=done")),
            Err("repeated parameter status".to_owned())
        );
    }
}
