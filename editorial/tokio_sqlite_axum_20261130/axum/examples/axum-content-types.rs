use axum::{
    body::Body,
    http::{header, HeaderMap, Request},
    response::IntoResponse,
    routing::get,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

// HeaderMap is an extractor too; names are case-insensitive.
async fn report(headers: HeaderMap) -> impl IntoResponse {
    let language = headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("en");
    let reply = [
        (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
        (header::CACHE_CONTROL, "no-store"),
        (header::CONTENT_LANGUAGE, language),
    ];
    (reply, "day,tasks\r\nmon,3\r\n").into_response()
}

fn main() {
    let app: Router = Router::new().route("/report", get(report));
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        let request = Request::builder()
            .uri("/report")
            .header("Accept-Language", "de")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        for (name, value) in response.headers() {
            println!("{name}: {}", value.to_str().unwrap());
        }
    });
}
