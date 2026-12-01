//! Lab: mount routers under a prefix with `nest`, combine routers side by
//! side with `merge`, and give the API its own fallback.
use axum::{
    body::{to_bytes, Body},
    extract::Path,
    http::{Request, StatusCode, Uri},
    routing::get,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

/// Task routes, written relative to wherever they are mounted.
fn task_routes() -> Router {
    Router::new()
        .route("/", get(list_tasks))
        .route("/{id}", get(show_task))
}

async fn list_tasks(uri: Uri) -> String {
    format!("all tasks (handler saw {})", uri.path())
}

async fn show_task(Path(id): Path<u32>, uri: Uri) -> String {
    format!("task {id} (handler saw {})", uri.path())
}

/// One user's routes; `{user}` is captured by the prefix they are nested under.
fn user_routes() -> Router {
    Router::new().route("/tasks", get(user_tasks))
}

async fn user_tasks(Path(user): Path<String>) -> String {
    format!("tasks of {user}")
}

fn health_routes() -> Router {
    Router::new().route("/health", get(|| async { "ok" }))
}

async fn api_not_found() -> (StatusCode, &'static str) {
    (StatusCode::NOT_FOUND, "unknown API endpoint")
}

async fn page_not_found() -> (StatusCode, &'static str) {
    (StatusCode::NOT_FOUND, "page not found")
}

/// The versioned API: tasks under /tasks, one user's tasks under
/// /users/{user}, and a fallback for unknown API paths.
fn api() -> Router {
    // TODO: nest task_routes() under /tasks and user_routes() under
    // /users/{user}, then make api_not_found this router's fallback.
    todo!("build the API router")
}

fn app() -> Router {
    // TODO: mount api() under /api/v1 with `nest`; health stays merged.
    Router::new()
        .merge(health_routes())
        .fallback(page_not_found)
}

async fn send(app: &Router, method: &str, uri: &str) -> (StatusCode, String) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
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
            ("GET", "/health", StatusCode::OK, "ok"),
            (
                "GET",
                "/api/v1/tasks",
                StatusCode::OK,
                "all tasks (handler saw /)",
            ),
            (
                "GET",
                "/api/v1/tasks/7",
                StatusCode::OK,
                "task 7 (handler saw /7)",
            ),
            (
                "GET",
                "/api/v1/users/ann/tasks",
                StatusCode::OK,
                "tasks of ann",
            ),
            (
                "GET",
                "/api/v1/projects",
                StatusCode::NOT_FOUND,
                "unknown API endpoint",
            ),
            (
                "GET",
                "/api/v1/tasks/7/notes",
                StatusCode::NOT_FOUND,
                "unknown API endpoint",
            ),
            (
                "GET",
                "/api/v2/tasks",
                StatusCode::NOT_FOUND,
                "page not found",
            ),
            ("GET", "/about", StatusCode::NOT_FOUND, "page not found"),
            ("POST", "/api/v1/tasks", StatusCode::METHOD_NOT_ALLOWED, ""),
        ];
        for (method, uri, status, body) in checks {
            let actual = send(&app, method, uri).await;
            assert_eq!(actual, (status, body.to_owned()), "{method} {uri}");
            println!("{method} {uri} -> {} {}", actual.0, actual.1);
        }
    });
    println!("axum-nest-merge: all checks passed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_handlers_see_the_path_below_the_prefix() {
        assert_eq!(
            run(send(&app(), "GET", "/api/v1/tasks/7")),
            (StatusCode::OK, "task 7 (handler saw /7)".to_owned())
        );
    }

    #[test]
    fn each_area_has_its_own_fallback() {
        let app = app();
        assert_eq!(
            run(send(&app, "GET", "/api/v1/nope")).1,
            "unknown API endpoint"
        );
        assert_eq!(run(send(&app, "GET", "/nope")).1, "page not found");
    }
}
