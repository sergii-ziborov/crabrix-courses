use axum::{
    body::{to_bytes, Body},
    extract::DefaultBodyLimit,
    http::Request,
    routing::post,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

fn main() {
    // String, Bytes and (on desktop) Json read at most 8 bytes on this router.
    let app: Router = Router::new()
        .route("/echo", post(|body: String| async move { body }))
        .layer(DefaultBodyLimit::max(8));
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        for text in ["8 bytes!", "nine byte"] {
            let request = Request::builder()
                .method("POST")
                .uri("/echo")
                .body(Body::from(text))
                .unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            let status = response.status();
            let body = to_bytes(response.into_body(), 1024).await.unwrap();
            println!(
                "{} bytes -> {status} {}",
                text.len(),
                String::from_utf8_lossy(&body)
            );
        }
    });
}
