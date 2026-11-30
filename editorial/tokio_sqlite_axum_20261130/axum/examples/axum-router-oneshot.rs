use axum::{
    body::{to_bytes, Body},
    http::Request,
    routing::get,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

async fn ping() -> &'static str {
    "pong"
}

fn main() {
    let app: Router = Router::new().route("/ping", get(ping));
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        let request = Request::builder().uri("/ping").body(Body::empty()).unwrap();
        // The Router is a tower Service: oneshot waits until it is
        // ready, calls it once and returns the Response.
        let response = app.oneshot(request).await.unwrap();
        println!("status: {}", response.status());
        let body = to_bytes(response.into_body(), 1024).await.unwrap();
        println!("body: {}", String::from_utf8_lossy(&body));
    });
}
