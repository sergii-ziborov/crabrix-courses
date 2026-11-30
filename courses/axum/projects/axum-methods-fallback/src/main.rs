//! Lab: one path, several methods, an automatic 405 and an explicit 404.
use axum::{
    body::{to_bytes, Body},
    http::{header, Method, Request, StatusCode, Uri},
    routing::get,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

async fn list_tasks() -> &'static str {
    "no tasks yet"
}

async fn create_task() -> (StatusCode, &'static str) {
    todo!("answer 201 Created with the body created")
}

async fn health() -> &'static str {
    "ok"
}

async fn not_found(method: Method, uri: Uri) -> (StatusCode, String) {
    todo!("answer 404 with: no route for METHOD /path")
}

fn app() -> Router {
    Router::new()
        // TODO: add POST /tasks -> create_task to the same route
        // and install not_found as the fallback.
        .route("/tasks", get(list_tasks))
        .route("/health", get(health))
}

/// Status, `allow` header (if any) and body text of one in-memory request.
async fn send(app: &Router, method: &str, uri: &str) -> (StatusCode, String, String) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let allow = response
        .headers()
        .get(header::ALLOW)
        .map(|value| value.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    (status, allow, String::from_utf8(bytes.to_vec()).unwrap())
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
            ("GET", "/tasks", StatusCode::OK, "", "no tasks yet"),
            ("POST", "/tasks", StatusCode::CREATED, "", "created"),
            (
                "DELETE",
                "/tasks",
                StatusCode::METHOD_NOT_ALLOWED,
                "GET,HEAD,POST",
                "",
            ),
            (
                "POST",
                "/health",
                StatusCode::METHOD_NOT_ALLOWED,
                "GET,HEAD",
                "",
            ),
            (
                "GET",
                "/missing",
                StatusCode::NOT_FOUND,
                "",
                "no route for GET /missing",
            ),
            (
                "PUT",
                "/tasks/7?x=1",
                StatusCode::NOT_FOUND,
                "",
                "no route for PUT /tasks/7",
            ),
        ];
        for (method, uri, status, allow, body) in checks {
            let actual = send(&app, method, uri).await;
            let expected = (status, allow.to_owned(), body.to_owned());
            assert_eq!(actual, expected, "{method} {uri}");
            println!("{method} {uri} -> {} allow=[{}]", actual.0, actual.1);
        }
    });
    println!("axum-methods-fallback: all checks passed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrong_method_on_a_known_path_is_405_with_allow() {
        let (status, allow, _) = run(send(&app(), "DELETE", "/tasks"));
        assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(allow, "GET,HEAD,POST");
    }

    #[test]
    fn unknown_path_reaches_the_fallback() {
        let (status, _, body) = run(send(&app(), "GET", "/nope"));
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body, "no route for GET /nope");
    }
}
