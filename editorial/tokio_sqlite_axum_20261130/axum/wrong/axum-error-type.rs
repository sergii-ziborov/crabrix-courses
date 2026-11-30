//! Lab: one error enum, one `IntoResponse` impl, and `?` in handlers.
use axum::{
    body::{to_bytes, Body},
    extract::Path,
    http::{Request, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use std::num::ParseIntError;
use tokio::runtime::Builder;
use tower::ServiceExt;

#[derive(Debug)]
enum ApiError {
    BadId(String),
    NotFound(u32),
    Archived(u32),
}

impl From<ParseIntError> for ApiError {
    fn from(error: ParseIntError) -> Self {
        ApiError::BadId(error.to_string())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            ApiError::BadId(reason) => (StatusCode::BAD_REQUEST, format!("bad task id: {reason}")),
            ApiError::NotFound(id) => (StatusCode::NOT_FOUND, format!("task {id} not found")),
            ApiError::Archived(id) => (StatusCode::GONE, format!("task {id} was archived")),
        };
        // Forgets the status: every error becomes a 200 OK text body.
        let _ = status;
        message.into_response()
    }
}

const TASKS: [(u32, &str, bool); 3] = [
    (1, "write docs", false),
    (2, "fix login", false),
    (3, "old idea", true),
];

fn find(id: u32) -> Result<&'static str, ApiError> {
    let (_, title, archived) = TASKS
        .iter()
        .find(|(task, _, _)| *task == id)
        .ok_or(ApiError::NotFound(id))?;
    if *archived {
        return Err(ApiError::Archived(id));
    }
    Ok(title)
}

async fn show(Path(raw): Path<String>) -> Result<String, ApiError> {
    let id: u32 = raw.parse()?;
    if id == 0 {
        return Err(ApiError::BadId("ids start at 1".to_owned()));
    }
    let title = find(id)?;
    Ok(format!("task {id}: {title}"))
}

fn app() -> Router {
    Router::new().route("/tasks/{id}", get(show))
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
    run(async {
        let app = app();
        let checks = [
            ("/tasks/1", StatusCode::OK, "task 1: write docs"),
            ("/tasks/2", StatusCode::OK, "task 2: fix login"),
            ("/tasks/99", StatusCode::NOT_FOUND, "task 99 not found"),
            ("/tasks/3", StatusCode::GONE, "task 3 was archived"),
            (
                "/tasks/0",
                StatusCode::BAD_REQUEST,
                "bad task id: ids start at 1",
            ),
            (
                "/tasks/abc",
                StatusCode::BAD_REQUEST,
                "bad task id: invalid digit found in string",
            ),
        ];
        for (uri, status, body) in checks {
            let actual = send(&app, uri).await;
            assert_eq!(actual, (status, body.to_owned()), "GET {uri}");
            println!("GET {uri} -> {} {}", actual.0, actual.1);
        }
    });
    println!("axum-error-type: all checks passed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_variant_has_its_own_status() {
        assert_eq!(
            ApiError::BadId("x".into()).into_response().status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            ApiError::NotFound(7).into_response().status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            ApiError::Archived(3).into_response().status(),
            StatusCode::GONE
        );
    }

    #[test]
    fn question_mark_converts_parse_errors() {
        let (status, body) = run(send(&app(), "/tasks/-4"));
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body.starts_with("bad task id:"), "{body}");
    }
}
