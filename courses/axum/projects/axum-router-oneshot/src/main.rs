//! Lab: build a Router and call it in memory with `oneshot`.
use axum::{
    body::{to_bytes, Body},
    extract::Path,
    http::{Request, StatusCode},
    routing::get,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

async fn health() -> &'static str {
    todo!("return the text ok")
}

async fn hello(Path(name): Path<String>) -> String {
    todo!("greet the captured name, for example Hello, Ferris!")
}

fn app() -> Router {
    // TODO: register GET /health -> health and GET /hello/{name} -> hello.
    Router::new()
}

/// Sends one in-memory request and returns the status and body text.
async fn send(app: &Router, method: &str, uri: &str) -> (StatusCode, String) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

fn run<F: std::future::Future>(future: F) -> F::Output {
    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(future)
}

fn main() {
    run(async {
        let app = app();
        let checks = [
            ("GET", "/health", StatusCode::OK, "ok"),
            ("GET", "/hello/Crabrix", StatusCode::OK, "Hello, Crabrix!"),
            ("GET", "/hello/Ferris", StatusCode::OK, "Hello, Ferris!"),
            ("GET", "/hello", StatusCode::NOT_FOUND, ""),
        ];
        for (method, uri, status, body) in checks {
            let actual = send(&app, method, uri).await;
            assert_eq!(actual, (status, body.to_owned()), "{method} {uri}");
            println!("{method} {uri} -> {}", actual.0);
        }
    });
    println!("axum-router-oneshot: all checks passed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_answers_ok() {
        let actual = run(send(&app(), "GET", "/health"));
        assert_eq!(actual, (StatusCode::OK, "ok".to_owned()));
    }

    #[test]
    fn hello_uses_the_captured_name() {
        let actual = run(send(&app(), "GET", "/hello/Ferris"));
        assert_eq!(actual, (StatusCode::OK, "Hello, Ferris!".to_owned()));
    }
}
