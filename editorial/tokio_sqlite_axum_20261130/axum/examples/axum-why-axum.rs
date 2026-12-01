use axum::{
    body::{to_bytes, Body},
    extract::Path,
    http::{header, Request},
    response::IntoResponse,
    routing::get,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

// The benchmark's endpoint as a plain async function. The phone profile has
// no serde_json, so the JSON text is written by hand.
async fn hello() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "application/json")],
        r#"{"message":"hello"}"#,
    )
}

// The argument type is the validation: a non-number never reaches the body.
async fn task(Path(id): Path<u32>) -> String {
    format!("task {id}")
}

fn main() {
    let app: Router = Router::new()
        .route("/api/hello", get(hello))
        .route("/api/tasks/{id}", get(task));
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        for uri in ["/api/hello", "/api/tasks/7", "/api/tasks/seven"] {
            let request = Request::builder().uri(uri).body(Body::empty()).unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            let status = response.status();
            let body = to_bytes(response.into_body(), 1024).await.unwrap();
            println!("{uri} -> {status} {}", String::from_utf8_lossy(&body));
        }
    });
}
