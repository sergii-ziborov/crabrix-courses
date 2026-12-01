use axum::{
    body::Body,
    http::{Request, StatusCode},
    routing::get,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

fn app() -> Router {
    Router::new().route("/health", get(|| async { "ok" }))
}

fn main() {
    // One row per request; adding a case is one line, and every row runs.
    let table = [
        ("GET", "/health", StatusCode::OK),
        ("HEAD", "/health", StatusCode::OK),
        ("POST", "/health", StatusCode::METHOD_NOT_ALLOWED),
        ("GET", "/Health", StatusCode::NOT_FOUND),
    ];
    let runtime = Builder::new_current_thread().build().unwrap();
    let failures = runtime.block_on(async {
        let mut failures = 0;
        for (method, uri, expected) in table {
            let request = Request::builder()
                .method(method)
                .uri(uri)
                .body(Body::empty())
                .unwrap();
            let status = app().oneshot(request).await.unwrap().status();
            let verdict = if status == expected { "ok" } else { "FAIL" };
            failures += usize::from(status != expected);
            println!("{verdict}: {method} {uri} -> {status}");
        }
        failures
    });
    println!("{failures} of {} cases failed", table.len());
}
