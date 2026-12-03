//! Device-profile checks for statements in the 1.1.0 lessons that no lab
//! asserts directly. verify.py runs this with a lab's Cargo.toml and lock.
use axum::{
    body::{to_bytes, Body, Bytes},
    extract::{DefaultBodyLimit, Request},
    http::{Method, StatusCode},
    routing::{get, post},
    Router,
};
use std::panic::{catch_unwind, AssertUnwindSafe};
use tokio::runtime::Builder;
use tower::ServiceExt;

async fn call(app: &Router, method: &str, uri: &str, body: Body, length: Option<&str>) -> (u16, String, String) {
    let mut request = Request::builder().method(method).uri(uri);
    if let Some(length) = length {
        request = request.header("content-length", length);
    }
    let response = app.clone().oneshot(request.body(body).unwrap()).await.unwrap();
    let status = response.status().as_u16();
    let allow = response.headers().get("allow").map(|v| v.to_str().unwrap().to_owned()).unwrap_or_default();
    let bytes = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    (status, allow, String::from_utf8_lossy(&bytes).into_owned())
}

fn panic_text(build: impl FnOnce() -> Router) -> String {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let result = catch_unwind(AssertUnwindSafe(build));
    std::panic::set_hook(previous);
    match result {
        Ok(_) => "no panic".to_owned(),
        Err(payload) => payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default(),
    }
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        // Body and Request extractors are not limited by DefaultBodyLimit.
        let limited = Router::new()
            .route("/body", post(|body: Body| async move { to_bytes(body, usize::MAX).await.unwrap().len().to_string() }))
            .route("/bytes", post(|body: Bytes| async move { body.len().to_string() }))
            .layer(DefaultBodyLimit::max(16));
        let forty = || Body::from("x".repeat(40));
        assert_eq!(call(&limited, "POST", "/body", forty(), None).await.2, "40");
        // The limit counts bytes read, not the content-length claim, in both directions.
        assert_eq!(call(&limited, "POST", "/bytes", forty(), Some("5")).await.0, 413);
        assert_eq!(call(&limited, "POST", "/bytes", Body::from("hi"), Some("999999")).await.0, 200);
        println!("body: Body extractor unlimited; DefaultBodyLimit counts bytes read");

        // A nested "/" route answers the bare prefix; a trailing slash does not match it.
        let nested = Router::new().nest("/api/tasks", Router::new().route("/", get(|| async { "list" })));
        assert_eq!(call(&nested, "GET", "/api/tasks", Body::empty(), None).await.0, 200);
        assert_eq!(call(&nested, "GET", "/api/tasks/", Body::empty(), None).await.0, 404);
        // method_not_allowed_fallback replaces the 405 body and keeps the allow header.
        let custom = Router::new()
            .route("/a", get(|| async { "a" }))
            .method_not_allowed_fallback(|method: Method| async move { (StatusCode::METHOD_NOT_ALLOWED, format!("no {method}")) });
        assert_eq!(call(&custom, "POST", "/a", Body::empty(), None).await, (405, "GET,HEAD".to_owned(), "no POST".to_owned()));
        println!("nest: bare prefix matched, trailing slash not; 405 fallback keeps allow");
    });
    let root = panic_text(|| Router::new().nest("/", Router::new().route("/x", get(|| async { "x" }))));
    assert!(root.contains("Nesting at the root is no longer supported"), "{root}");
    let overlap = panic_text(|| {
        Router::new().route("/x", get(|| async { "1" })).merge(Router::new().route("/x", get(|| async { "2" })))
    });
    assert!(overlap.contains("Overlapping method route"), "{overlap}");
    let fallbacks = panic_text(|| {
        Router::new().fallback(|| async { "a" }).merge(Router::new().fallback(|| async { "b" }))
    });
    assert!(fallbacks.contains("both have a fallback"), "{fallbacks}");
    println!("panics: nest at root, overlapping merge, two fallbacks merged");
    println!("device claims agree");
}
