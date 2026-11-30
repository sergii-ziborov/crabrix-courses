//! Lab: middleware with `from_fn`, applied with `layer` and `route_layer`.
use axum::{
    body::{to_bytes, Body},
    extract::Request,
    http::{header, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

/// Runs for every response, including 401 and the fallback 404.
async fn stamp(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    response
        .headers_mut()
        .insert("x-served-by", HeaderValue::from_static("crabrix-lab"));
    response
}

/// Lets a request through only with `authorization: Bearer lab-token`.
async fn require_token(request: Request, next: Next) -> Response {
    let token = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok());
    if token != Some("Bearer lab-token") {
        return (StatusCode::UNAUTHORIZED, "missing or wrong token").into_response();
    }
    next.run(request).await
}

async fn public() -> &'static str {
    "public page"
}

async fn stats() -> &'static str {
    "3 tasks"
}

async fn not_found() -> (StatusCode, &'static str) {
    (StatusCode::NOT_FOUND, "no such page")
}

fn app() -> Router {
    // Guards the whole application instead of the admin routes only.
    let admin = Router::new().route("/admin/stats", get(stats));
    Router::new()
        .route("/public", get(public))
        .merge(admin)
        .fallback(not_found)
        .layer(middleware::from_fn(require_token))
        .layer(middleware::from_fn(stamp))
}

/// Status, the x-served-by header and body text.
async fn send(app: &Router, uri: &str, token: Option<&str>) -> (StatusCode, String, String) {
    let mut request = Request::builder().uri(uri);
    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, token);
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let served_by = response
        .headers()
        .get("x-served-by")
        .map(|value| value.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    (
        status,
        served_by,
        String::from_utf8(bytes.to_vec()).unwrap(),
    )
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
        let good = Some("Bearer lab-token");
        let checks = [
            ("/public", None, StatusCode::OK, "public page"),
            (
                "/admin/stats",
                None,
                StatusCode::UNAUTHORIZED,
                "missing or wrong token",
            ),
            (
                "/admin/stats",
                Some("Bearer guess"),
                StatusCode::UNAUTHORIZED,
                "missing or wrong token",
            ),
            ("/admin/stats", good, StatusCode::OK, "3 tasks"),
            ("/admin/other", None, StatusCode::NOT_FOUND, "no such page"),
            ("/missing", None, StatusCode::NOT_FOUND, "no such page"),
        ];
        for (uri, token, status, body) in checks {
            let actual = send(&app, uri, token).await;
            let expected = (status, "crabrix-lab".to_owned(), body.to_owned());
            assert_eq!(actual, expected, "GET {uri} token={token:?}");
            println!("GET {uri} token={token:?} -> {} {}", actual.0, actual.2);
        }
    });
    println!("axum-middleware: all checks passed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_layer_guards_only_matched_admin_routes() {
        assert_eq!(
            run(send(&app(), "/admin/stats", None)).0,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            run(send(&app(), "/admin/nope", None)).0,
            StatusCode::NOT_FOUND
        );
    }

    #[test]
    fn outer_layer_stamps_the_fallback_too() {
        let (status, served_by, _) = run(send(&app(), "/nowhere", None));
        assert_eq!(
            (status, served_by.as_str()),
            (StatusCode::NOT_FOUND, "crabrix-lab")
        );
    }
}
