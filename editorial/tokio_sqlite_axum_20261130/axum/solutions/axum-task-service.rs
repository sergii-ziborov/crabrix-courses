//! Core lab: a Router with shared State and Path captures that answers
//! 200, 201, 404 and 409, verified with in-memory requests.
use axum::{
    body::{to_bytes, Body},
    extract::{Path, State},
    http::{Request, StatusCode},
    routing::get,
    Router,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::runtime::Builder;
use tower::ServiceExt;

/// Task titles by id, shared by every handler call.
type Tasks = Arc<Mutex<HashMap<u32, String>>>;

/// GET /tasks/{id}: 200 with the title, or 404.
async fn show_task(State(tasks): State<Tasks>, Path(id): Path<u32>) -> (StatusCode, String) {
    match tasks.lock().unwrap().get(&id) {
        Some(title) => (StatusCode::OK, title.clone()),
        None => (StatusCode::NOT_FOUND, format!("task {id} not found")),
    }
}

/// POST /tasks/{id} with the title as the body:
/// 201 created, 200 for an identical retry, 409 for a different title,
/// 400 for an empty title. A rejected request never changes the map.
async fn create_task(
    State(tasks): State<Tasks>,
    Path(id): Path<u32>,
    title: String,
) -> (StatusCode, String) {
    let title = title.trim().to_owned();
    if title.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            "title must not be empty".to_owned(),
        );
    }
    let mut tasks = tasks.lock().unwrap();
    match tasks.get(&id) {
        Some(existing) if *existing == title => {
            (StatusCode::OK, format!("task {id} already exists"))
        }
        Some(_) => (
            StatusCode::CONFLICT,
            format!("task {id} has a different title"),
        ),
        None => {
            tasks.insert(id, title);
            (StatusCode::CREATED, format!("created task {id}"))
        }
    }
}

fn app(tasks: Tasks) -> Router {
    Router::new()
        .route("/tasks/{id}", get(show_task).post(create_task))
        .with_state(tasks)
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
    let tasks = Tasks::default();
    run(async {
        let app = app(tasks.clone());
        let steps = [
            (
                "GET",
                "/tasks/1",
                "",
                StatusCode::NOT_FOUND,
                "task 1 not found",
            ),
            (
                "POST",
                "/tasks/1",
                "write tests",
                StatusCode::CREATED,
                "created task 1",
            ),
            ("GET", "/tasks/1", "", StatusCode::OK, "write tests"),
            (
                "POST",
                "/tasks/1",
                "write tests",
                StatusCode::OK,
                "task 1 already exists",
            ),
            (
                "POST",
                "/tasks/1",
                "ship it",
                StatusCode::CONFLICT,
                "task 1 has a different title",
            ),
            ("GET", "/tasks/1", "", StatusCode::OK, "write tests"),
            (
                "POST",
                "/tasks/2",
                "   ",
                StatusCode::BAD_REQUEST,
                "title must not be empty",
            ),
            (
                "GET",
                "/tasks/2",
                "",
                StatusCode::NOT_FOUND,
                "task 2 not found",
            ),
        ];
        for (method, uri, body, status, text) in steps {
            let actual = send(&app, method, uri, body).await;
            assert_eq!(actual, (status, text.to_owned()), "{method} {uri} {body:?}");
            println!("{method} {uri} -> {} {}", actual.0, actual.1);
        }
        let (status, _) = send(&app, "POST", "/tasks/abc", "x").await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "non-numeric id");
        let (status, _) = send(&app, "DELETE", "/tasks/1", "").await;
        assert_eq!(
            status,
            StatusCode::METHOD_NOT_ALLOWED,
            "DELETE is not routed"
        );
    });
    assert_eq!(tasks.lock().unwrap().len(), 1, "only task 1 was stored");
    println!("axum-task-service: all checks passed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_task_is_404() {
        let actual = run(send(&app(Tasks::default()), "GET", "/tasks/9", ""));
        assert_eq!(
            actual,
            (StatusCode::NOT_FOUND, "task 9 not found".to_owned())
        );
    }

    #[test]
    fn create_then_read_is_201_then_200() {
        let app = app(Tasks::default());
        run(async {
            assert_eq!(
                send(&app, "POST", "/tasks/4", "plan").await.0,
                StatusCode::CREATED
            );
            assert_eq!(
                send(&app, "GET", "/tasks/4", "").await,
                (StatusCode::OK, "plan".to_owned())
            );
        });
    }

    #[test]
    fn conflicting_create_is_409_and_keeps_the_original() {
        let tasks = Tasks::default();
        let app = app(tasks.clone());
        run(async {
            send(&app, "POST", "/tasks/5", "first").await;
            assert_eq!(
                send(&app, "POST", "/tasks/5", "second").await.0,
                StatusCode::CONFLICT
            );
        });
        assert_eq!(tasks.lock().unwrap()[&5], "first");
    }
}
