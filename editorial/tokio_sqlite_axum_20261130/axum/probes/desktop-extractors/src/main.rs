//! DESKTOP ONLY: what Axum 0.8.9's default `Query` and `Json` extractors do
//! with the inputs the raw-query and content-types lessons handle by hand.
use axum::{
    body::{to_bytes, Body},
    extract::Query,
    http::Request,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use tower::ServiceExt;

#[derive(Deserialize, Debug)]
#[allow(dead_code)]
struct Params {
    status: Option<String>,
    limit: Option<u8>,
}

#[derive(Deserialize, Debug)]
#[allow(dead_code)]
struct Note {
    text: String,
}

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/q", get(|Query(p): Query<Params>| async move { format!("{p:?}") }))
        .route("/j", post(|Json(n): Json<Note>| async move { format!("{n:?}") }));
    let cases = [
        ("GET", "/q?status=open&status=done", "", ""),
        ("GET", "/q?colour=red", "", ""),
        ("GET", "/q?limit=300", "", ""),
        ("GET", "/q?status=a+b%21", "", ""),
        ("POST", "/j", "text/plain", "{\"text\":\"a\"}"),
        ("POST", "/j", "application/json", "{\"text\":"),
        ("POST", "/j", "application/json", "{\"text\":5}"),
        ("POST", "/j", "application/json; charset=utf-8", "{\"text\":\"ok\"}"),
    ];
    for (method, uri, content_type, body) in cases {
        let mut request = Request::builder().method(method).uri(uri);
        if !content_type.is_empty() {
            request = request.header("content-type", content_type);
        }
        let response = app.clone().oneshot(request.body(Body::from(body)).unwrap()).await.unwrap();
        let status = response.status().as_u16();
        let text = to_bytes(response.into_body(), 10_000).await.unwrap();
        println!("{method} {uri} [{content_type}] -> {status} {}", String::from_utf8_lossy(&text));
    }
}
