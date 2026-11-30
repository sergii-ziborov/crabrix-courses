use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    routing::get,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

fn main() {
    let app: Router = Router::new()
        .route(
            "/items",
            get(|| async { "all items" }).post(|| async { StatusCode::CREATED }),
        )
        .fallback(|| async { (StatusCode::NOT_FOUND, "nothing here") });
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        for (method, uri) in [
            ("GET", "/items"),
            ("POST", "/items"),
            ("PATCH", "/items"),
            ("GET", "/elsewhere"),
        ] {
            let request = Request::builder()
                .method(method)
                .uri(uri)
                .body(Body::empty())
                .unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            let allow = response.headers().get(header::ALLOW).cloned();
            println!("{method} {uri} -> {} allow={allow:?}", response.status());
        }
    });
}
