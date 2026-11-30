use axum::{
    body::{to_bytes, Body},
    extract::State,
    http::Request,
    routing::post,
    Router,
};
use std::sync::{Arc, Mutex};
use tokio::runtime::Builder;
use tower::ServiceExt;

#[derive(Clone, Default)]
struct Likes {
    total: Arc<Mutex<u32>>,
}

async fn like(State(likes): State<Likes>) -> String {
    let mut total = likes.total.lock().unwrap();
    *total += 1;
    format!("likes: {total}")
}

fn main() {
    let likes = Likes::default();
    let app: Router = Router::new()
        .route("/like", post(like))
        .with_state(likes.clone());
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        for _ in 0..3 {
            let request = Request::builder()
                .method("POST")
                .uri("/like")
                .body(Body::empty())
                .unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            let body = to_bytes(response.into_body(), 64).await.unwrap();
            println!("{}", String::from_utf8_lossy(&body));
        }
    });
    // The caller kept a clone of the same Arc, so it sees every update.
    println!("seen outside the router: {}", likes.total.lock().unwrap());
}
