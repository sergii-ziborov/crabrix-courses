use axum::{
    body::{to_bytes, Body},
    http::{Request, Uri},
    routing::get,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

fn main() {
    // nest adds a prefix and strips it again before the inner router matches.
    let v2 = Router::new().route(
        "/items",
        get(|uri: Uri| async move { format!("v2 saw {uri}") }),
    );
    // merge combines routes at the same level, with no prefix.
    let admin = Router::new().route("/admin/ping", get(|| async { "pong" }));
    let app: Router = Router::new().nest("/v2", v2).merge(admin);
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        for path in ["/v2/items", "/admin/ping", "/items"] {
            let request = Request::builder().uri(path).body(Body::empty()).unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            let status = response.status();
            let body = to_bytes(response.into_body(), 1024).await.unwrap();
            println!("{path} -> {status} {}", String::from_utf8_lossy(&body));
        }
    });
}
