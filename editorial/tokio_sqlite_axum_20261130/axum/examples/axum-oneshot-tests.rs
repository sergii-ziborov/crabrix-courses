use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
    routing::get,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

fn app() -> Router {
    Router::new().route("/version", get(|| async { "1.0.0" }))
}

/// One runtime per call: no #[tokio::test] macro is needed.
fn run<F: std::future::Future>(future: F) -> F::Output {
    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(future)
}

async fn get_text(app: Router, uri: &str) -> (StatusCode, String) {
    let request = Request::builder().uri(uri).body(Body::empty()).unwrap();
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), 1024).await.unwrap();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

fn main() {
    println!("{:?}", run(get_text(app(), "/version")));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_plain_text() {
        assert_eq!(
            run(get_text(app(), "/version")),
            (StatusCode::OK, "1.0.0".to_owned())
        );
    }
}
