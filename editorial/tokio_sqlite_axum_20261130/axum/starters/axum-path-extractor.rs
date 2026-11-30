//! Lab: typed `Path` captures, a `String` body and a raw query string.
use axum::{
    body::{to_bytes, Body},
    extract::{Path, RawQuery},
    http::{Request, StatusCode},
    routing::{get, post},
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

async fn show_task() -> String {
    // TODO: extract the {id} capture as Path<u32>.
    todo!("return task ID")
}

async fn user_task() -> String {
    // TODO: extract both captures as Path<(String, u32)>.
    todo!("return USER owns task ID")
}

async fn add_note() -> (StatusCode, String) {
    // TODO: extract Path<u32> and the request body as String (body last).
    todo!("return 201 and: note for task ID: BODY")
}

async fn search() -> String {
    // TODO: extract RawQuery and echo it, or say: no query
    todo!("echo the raw query string")
}

fn app() -> Router {
    Router::new()
        .route("/tasks/{id}", get(show_task))
        .route("/users/{user}/tasks/{id}", get(user_task))
        .route("/tasks/{id}/notes", post(add_note))
        .route("/search", get(search))
}

async fn send(app: &Router, method: &str, uri: &str, body: &str) -> (StatusCode, String) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::from(body.to_owned()))
        .unwrap();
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
            ("GET", "/tasks/7", "", StatusCode::OK, "task 7"),
            (
                "GET",
                "/users/ann/tasks/3",
                "",
                StatusCode::OK,
                "ann owns task 3",
            ),
            (
                "GET",
                "/users/ann%20lee/tasks/3",
                "",
                StatusCode::OK,
                "ann lee owns task 3",
            ),
            (
                "POST",
                "/tasks/5/notes",
                "buy milk",
                StatusCode::CREATED,
                "note for task 5: buy milk",
            ),
            (
                "GET",
                "/search?q=rust&page=2",
                "",
                StatusCode::OK,
                "q=rust&page=2",
            ),
            ("GET", "/search", "", StatusCode::OK, "no query"),
        ];
        for (method, uri, body, status, text) in checks {
            let actual = send(&app, method, uri, body).await;
            assert_eq!(actual, (status, text.to_owned()), "{method} {uri}");
            println!("{method} {uri} -> {} {}", actual.0, actual.1);
        }
        // A capture that does not parse as u32 is rejected before the handler runs.
        for uri in ["/tasks/seven", "/tasks/-1", "/users/ann/tasks/x"] {
            let (status, text) = send(&app, "GET", uri, "").await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "GET {uri}");
            println!("GET {uri} -> {status} {text}");
        }
    });
    println!("axum-path-extractor: all checks passed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tuple_path_reads_both_captures_in_order() {
        let actual = run(send(&app(), "GET", "/users/bo/tasks/12", ""));
        assert_eq!(actual, (StatusCode::OK, "bo owns task 12".to_owned()));
    }

    #[test]
    fn non_numeric_id_is_a_400_rejection() {
        let (status, _) = run(send(&app(), "GET", "/tasks/abc", ""));
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[test]
    fn body_extractor_receives_the_request_text() {
        let actual = run(send(&app(), "POST", "/tasks/1/notes", "hi"));
        assert_eq!(
            actual,
            (StatusCode::CREATED, "note for task 1: hi".to_owned())
        );
    }
}
