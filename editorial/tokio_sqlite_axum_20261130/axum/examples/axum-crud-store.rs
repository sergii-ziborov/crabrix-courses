use axum::{
    body::Body,
    extract::{Path, State},
    http::{Request, StatusCode},
    routing::put,
    Router,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::runtime::Builder;
use tower::ServiceExt;

type Settings = Arc<Mutex<HashMap<String, String>>>;

// PUT stores the value at a key the client chose: 201 when new, 204 when replaced.
async fn put_setting(
    State(map): State<Settings>,
    Path(key): Path<String>,
    value: String,
) -> StatusCode {
    match map.lock().unwrap().insert(key, value) {
        None => StatusCode::CREATED,
        Some(_) => StatusCode::NO_CONTENT,
    }
}

async fn delete_setting(State(map): State<Settings>, Path(key): Path<String>) -> StatusCode {
    match map.lock().unwrap().remove(&key) {
        Some(_) => StatusCode::NO_CONTENT,
        None => StatusCode::NOT_FOUND,
    }
}

fn main() {
    let app: Router = Router::new()
        .route("/settings/{key}", put(put_setting).delete(delete_setting))
        .with_state(Settings::default());
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        for method in ["PUT", "PUT", "DELETE", "DELETE"] {
            let request = Request::builder()
                .method(method)
                .uri("/settings/theme")
                .body(Body::from("dark"))
                .unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            println!("{method} /settings/theme -> {}", response.status());
        }
    });
}
