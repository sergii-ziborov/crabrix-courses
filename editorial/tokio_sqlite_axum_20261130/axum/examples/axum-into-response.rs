use axum::{
    body::{to_bytes, Body},
    http::{header, Request, StatusCode},
    response::IntoResponse,
    routing::get,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

// A tuple is a response: status first, header pairs next, body last.
async fn export() -> impl IntoResponse {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/csv"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"tasks.csv\"",
            ),
        ],
        "id,title\n1,write docs\n",
    )
}

fn main() {
    let app: Router = Router::new().route("/export", get(export));
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        let request = Request::builder()
            .uri("/export")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        println!("status: {}", response.status());
        for (name, value) in response.headers() {
            println!("{name}: {}", value.to_str().unwrap());
        }
        let body = to_bytes(response.into_body(), 1024).await.unwrap();
        print!("{}", String::from_utf8_lossy(&body));
    });
}
