//! Lab: build responses from status, headers and body, and from your own type.
use axum::{
    body::{to_bytes, Body},
    extract::Path,
    http::{header, Request, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

/// A task view that knows how to become an HTTP response.
struct TaskView {
    id: u32,
    title: String,
}

/// Minimal JSON string escaping; the on-device profile has no serde_json.
fn json_string(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

impl IntoResponse for TaskView {
    fn into_response(self) -> Response {
        let body = format!(
            "{{\"id\":{},\"title\":{}}}",
            self.id,
            json_string(&self.title)
        );
        (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, "application/json".to_owned()),
                (
                    header::HeaderName::from_static("x-task-id"),
                    self.id.to_string(),
                ),
            ],
            body,
        )
            .into_response()
    }
}

async fn show(Path(id): Path<u32>) -> TaskView {
    let title = if id == 2 { "say \"hi\"" } else { "write docs" };
    TaskView {
        id,
        title: title.to_owned(),
    }
}

async fn create() -> impl IntoResponse {
    (
        StatusCode::CREATED,
        [(header::LOCATION, "/tasks/3")],
        "created",
    )
}

async fn purge() -> StatusCode {
    StatusCode::NO_CONTENT
}

fn app() -> Router {
    Router::new()
        .route("/tasks/{id}", get(show).delete(purge))
        .route("/tasks", axum::routing::post(create))
}

/// Status, the named header (or empty) and body text.
async fn send(app: &Router, method: &str, uri: &str, name: &str) -> (StatusCode, String, String) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let header = response
        .headers()
        .get(name)
        .map(|value| value.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    (status, header, String::from_utf8(bytes.to_vec()).unwrap())
}

fn run<F: std::future::Future>(future: F) -> F::Output {
    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(future)
}

fn main() {
    run(async {
        let app = app();
        let checks = [
            (
                "GET",
                "/tasks/1",
                "content-type",
                StatusCode::OK,
                "application/json",
                r#"{"id":1,"title":"write docs"}"#,
            ),
            (
                "GET",
                "/tasks/1",
                "x-task-id",
                StatusCode::OK,
                "1",
                r#"{"id":1,"title":"write docs"}"#,
            ),
            (
                "GET",
                "/tasks/2",
                "content-type",
                StatusCode::OK,
                "application/json",
                r#"{"id":2,"title":"say \"hi\""}"#,
            ),
            (
                "POST",
                "/tasks",
                "location",
                StatusCode::CREATED,
                "/tasks/3",
                "created",
            ),
            (
                "DELETE",
                "/tasks/3",
                "content-type",
                StatusCode::NO_CONTENT,
                "",
                "",
            ),
        ];
        for (method, uri, name, status, value, body) in checks {
            let actual = send(&app, method, uri, name).await;
            assert_eq!(
                actual,
                (status, value.to_owned(), body.to_owned()),
                "{method} {uri} {name}"
            );
            println!("{method} {uri} -> {} {name}: {value:?}", actual.0);
        }
    });
    println!("axum-into-response: all checks passed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_view_is_json_with_its_id_header() {
        let (status, kind, body) = run(send(&app(), "GET", "/tasks/9", "content-type"));
        assert_eq!(
            (status, kind.as_str()),
            (StatusCode::OK, "application/json")
        );
        assert_eq!(body, r#"{"id":9,"title":"write docs"}"#);
    }

    #[test]
    fn a_plain_string_is_text_not_json() {
        let response = "hello".into_response();
        let kind = response.headers().get(header::CONTENT_TYPE).unwrap();
        assert_eq!(kind, "text/plain; charset=utf-8");
    }

    #[test]
    fn json_string_escapes_quotes_and_backslashes() {
        assert_eq!(json_string(r#"a"b\c"#), r#""a\"b\\c""#);
    }
}
