//! Lab: read content-type and accept from the request headers, refuse what
//! the service cannot handle with 415 and 406, and answer in the format the
//! client asked for.
use axum::{
    body::{to_bytes, Body},
    extract::{Path, State},
    http::{header, HeaderMap, Request, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use std::sync::{Arc, Mutex};
use tokio::runtime::Builder;
use tower::ServiceExt;

type Notes = Arc<Mutex<Vec<String>>>;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Format {
    Text,
    Json,
    Csv,
}

/// The media type of a header value: before any `;`, trimmed, lowercase.
fn media_type(value: &str) -> String {
    value
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
}

fn json_string(text: &str) -> String {
    let escaped = text.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

/// RFC 4180: a field with a comma, quote or line break is quoted, and
/// quotes inside it are doubled.
fn csv_field(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

/// True when content-type is text/plain, with or without parameters such
/// as `charset=utf-8`, in any letter case.
fn is_plain_text(headers: &HeaderMap) -> bool {
    // Compares the whole header value, parameters and letter case included.
    headers
        .get(header::CONTENT_TYPE)
        .is_some_and(|value| value == "text/plain")
}

/// The first format the client lists that this service can produce. No
/// accept header means plain text; None means nothing acceptable (406).
/// This lab ignores q-weights; see the lesson for what a full parser adds.
fn negotiate(headers: &HeaderMap) -> Option<Format> {
    let Some(accept) = headers.get(header::ACCEPT) else {
        return Some(Format::Text);
    };
    let accept = accept.to_str().ok()?;
    accept
        .split(',')
        .find_map(|item| match media_type(item).as_str() {
            "text/plain" | "text/*" | "*/*" => Some(Format::Text),
            "application/json" => Some(Format::Json),
            "text/csv" => Some(Format::Csv),
            _ => None,
        })
}

/// POST /notes: 415 unless the body is declared as text/plain.
async fn create(State(notes): State<Notes>, headers: HeaderMap, body: String) -> Response {
    if !is_plain_text(&headers) {
        return (
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "send the note as text/plain",
        )
            .into_response();
    }
    let mut notes = notes.lock().unwrap();
    notes.push(body.trim().to_owned());
    (StatusCode::CREATED, format!("note {}", notes.len())).into_response()
}

/// GET /notes/{id}: 404, 406, or the note as text, JSON or CSV. Every
/// answer says `vary: accept`, because it depends on that header.
async fn show(State(notes): State<Notes>, Path(id): Path<usize>, headers: HeaderMap) -> Response {
    let vary = [(header::VARY, "accept")];
    let notes = notes.lock().unwrap();
    let Some(text) = id.checked_sub(1).and_then(|index| notes.get(index)) else {
        return (StatusCode::NOT_FOUND, vary, format!("note {id} not found")).into_response();
    };
    let Some(format) = negotiate(&headers) else {
        return (
            StatusCode::NOT_ACCEPTABLE,
            vary,
            "available: text/plain, application/json, text/csv",
        )
            .into_response();
    };
    let (content_type, body) = match format {
        Format::Text => ("text/plain; charset=utf-8", text.clone()),
        Format::Json => (
            "application/json",
            format!("{{\"id\":{id},\"text\":{}}}", json_string(text)),
        ),
        Format::Csv => (
            "text/csv; charset=utf-8",
            format!("id,text\r\n{id},{}\r\n", csv_field(text)),
        ),
    };
    let headers = [
        (header::CONTENT_TYPE, content_type),
        (header::VARY, "accept"),
    ];
    (headers, body).into_response()
}

fn app(notes: Notes) -> Router {
    Router::new()
        .route("/notes", post(create))
        .route("/notes/{id}", get(show))
        .with_state(notes)
}

fn seeded() -> Notes {
    let notes = vec!["buy milk".to_owned(), "call \"Ann\", then Bob".to_owned()];
    Arc::new(Mutex::new(notes))
}

#[derive(Debug, PartialEq)]
struct Answer {
    status: u16,
    content_type: String,
    vary: String,
    body: String,
}

fn header_text(headers: &HeaderMap, name: header::HeaderName) -> String {
    headers
        .get(name)
        .map(|value| value.to_str().unwrap().to_owned())
        .unwrap_or_default()
}

async fn send(
    app: &Router,
    method: &str,
    uri: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> Answer {
    let mut request = Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let request = request.body(Body::from(body.to_owned())).unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let content_type = header_text(response.headers(), header::CONTENT_TYPE);
    let vary = header_text(response.headers(), header::VARY);
    let status = response.status().as_u16();
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    let body = String::from_utf8(bytes.to_vec()).unwrap();
    Answer {
        status,
        content_type,
        vary,
        body,
    }
}

fn run<F: std::future::Future>(future: F) -> F::Output {
    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(future)
}

fn main() {
    const PLAIN: &str = "text/plain; charset=utf-8";
    let notes = seeded();
    run(async {
        let app = app(notes.clone());
        let posts = [
            ("text/plain", 201, "note 3"),
            ("text/plain; charset=utf-8", 201, "note 4"),
            ("Text/Plain", 201, "note 5"),
            ("application/json", 415, "send the note as text/plain"),
            ("", 415, "send the note as text/plain"),
        ];
        for (content_type, status, text) in posts {
            let headers: &[(&str, &str)] = if content_type.is_empty() {
                &[]
            } else {
                &[("content-type", content_type)]
            };
            let answer = send(&app, "POST", "/notes", headers, "water plants").await;
            assert_eq!(
                (answer.status, answer.body.as_str()),
                (status, text),
                "POST with content-type {content_type:?}"
            );
            println!(
                "POST /notes [{content_type}] -> {} {}",
                answer.status, answer.body
            );
        }
        let gets = [
            ("/notes/1", "", 200, PLAIN, "buy milk"),
            ("/notes/1", "*/*", 200, PLAIN, "buy milk"),
            (
                "/notes/2",
                "application/json",
                200,
                "application/json",
                r#"{"id":2,"text":"call \"Ann\", then Bob"}"#,
            ),
            (
                "/notes/2",
                "text/csv",
                200,
                "text/csv; charset=utf-8",
                "id,text\r\n2,\"call \"\"Ann\"\", then Bob\"\r\n",
            ),
            (
                "/notes/1",
                "image/png, application/json;q=0.5",
                200,
                "application/json",
                r#"{"id":1,"text":"buy milk"}"#,
            ),
            (
                "/notes/1",
                "image/png",
                406,
                PLAIN,
                "available: text/plain, application/json, text/csv",
            ),
            ("/notes/9", "", 404, PLAIN, "note 9 not found"),
        ];
        for (uri, accept, status, content_type, text) in gets {
            let headers: &[(&str, &str)] = if accept.is_empty() {
                &[]
            } else {
                &[("accept", accept)]
            };
            let answer = send(&app, "GET", uri, headers, "").await;
            let expected = Answer {
                status,
                content_type: content_type.to_owned(),
                vary: "accept".to_owned(),
                body: text.to_owned(),
            };
            assert_eq!(answer, expected, "GET {uri} accept {accept:?}");
            println!(
                "GET {uri} [{accept}] -> {} {}",
                answer.status, answer.content_type
            );
        }
    });
    assert_eq!(
        notes.lock().unwrap().len(),
        5,
        "only the three text/plain posts were stored"
    );
    println!("axum-content-types: all checks passed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn charset_parameter_is_still_plain_text() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::CONTENT_TYPE,
            "text/plain;charset=UTF-8".parse().unwrap(),
        );
        assert!(is_plain_text(&headers));
        headers.insert(header::CONTENT_TYPE, "text/plainish".parse().unwrap());
        assert!(!is_plain_text(&headers));
    }

    #[test]
    fn unsupported_accept_is_406_with_vary() {
        let answer = run(send(
            &app(seeded()),
            "GET",
            "/notes/1",
            &[("accept", "text/html")],
            "",
        ));
        assert_eq!((answer.status, answer.vary.as_str()), (406, "accept"));
    }

    #[test]
    fn first_listed_acceptable_format_wins() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::ACCEPT,
            "text/csv, application/json".parse().unwrap(),
        );
        assert_eq!(negotiate(&headers), Some(Format::Csv));
    }
}
