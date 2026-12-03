use axum::{
    body::{to_bytes, Body},
    extract::RawQuery,
    http::Request,
    response::IntoResponse,
    routing::get,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

const LETTERS: [&str; 5] = ["a", "b", "c", "d", "e"];

// Clamp the bounds instead of indexing past the end, and report the total.
async fn letters(RawQuery(raw): RawQuery) -> impl IntoResponse {
    let skip: usize = raw
        .as_deref()
        .and_then(|query| query.strip_prefix("skip="))
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let start = skip.min(LETTERS.len());
    let end = start.saturating_add(2).min(LETTERS.len());
    let total = [("x-total-count", LETTERS.len().to_string())];
    (total, LETTERS[start..end].join(","))
}

fn main() {
    let app: Router = Router::new().route("/letters", get(letters));
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        for uri in ["/letters", "/letters?skip=4", "/letters?skip=99"] {
            let request = Request::builder().uri(uri).body(Body::empty()).unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            let total = response.headers()["x-total-count"]
                .to_str()
                .unwrap()
                .to_owned();
            let body = to_bytes(response.into_body(), 1024).await.unwrap();
            println!("{uri} -> [{}] of {total}", String::from_utf8_lossy(&body));
        }
    });
}
