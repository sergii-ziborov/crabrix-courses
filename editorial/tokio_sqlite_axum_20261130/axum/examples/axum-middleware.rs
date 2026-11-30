use axum::{
    body::Body,
    extract::Request,
    http::StatusCode,
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::post,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

/// Rejects requests that announce a body larger than 16 bytes.
async fn small_bodies_only(request: Request, next: Next) -> Response {
    let declared = request
        .headers()
        .get("content-length")
        .and_then(|value| value.to_str().ok()?.parse::<u64>().ok());
    if declared.unwrap_or(0) > 16 {
        return (StatusCode::PAYLOAD_TOO_LARGE, "body too large").into_response();
    }
    next.run(request).await
}

fn main() {
    let app: Router = Router::new()
        .route("/echo", post(|body: String| async move { body }))
        .layer(middleware::from_fn(small_bodies_only));
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        for text in ["short", "this body is far too long"] {
            let request = Request::builder()
                .method("POST")
                .uri("/echo")
                .header("content-length", text.len())
                .body(Body::from(text))
                .unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            println!("{} bytes -> {}", text.len(), response.status());
        }
    });
}
