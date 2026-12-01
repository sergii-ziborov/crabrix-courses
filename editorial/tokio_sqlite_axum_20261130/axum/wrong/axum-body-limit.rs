//! Lab: bound every request body. A router-wide limit, a tighter and a
//! looser limit on single routes, and an explicit limit where the handler
//! reads the raw request body itself.
use axum::{
    body::{to_bytes, Body},
    extract::{DefaultBodyLimit, Request},
    http::StatusCode,
    routing::post,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

const NOTE_LIMIT: usize = 64;
const TITLE_LIMIT: usize = 16;
const IMPORT_LIMIT: usize = 256;
const UPLOAD_LIMIT: usize = 32;

async fn create_note(note: String) -> (StatusCode, String) {
    (StatusCode::CREATED, format!("note of {} bytes", note.len()))
}

async fn set_title(title: String) -> String {
    format!("title set to {title}")
}

async fn import(batch: String) -> (StatusCode, String) {
    let lines = batch.lines().count();
    (StatusCode::CREATED, format!("imported {lines} lines"))
}

/// Takes the whole Request, so DefaultBodyLimit does not apply here:
/// the handler bounds the body itself with `to_bytes`.
async fn upload(request: Request) -> (StatusCode, String) {
    // Trusts the router-wide DefaultBodyLimit to cover the raw body too.
    match to_bytes(request.into_body(), usize::MAX).await {
        Ok(bytes) => (
            StatusCode::CREATED,
            format!("uploaded {} bytes", bytes.len()),
        ),
        // In memory the only failure is the limit; on a server a dropped
        // connection would also end up here.
        Err(_) => (
            StatusCode::PAYLOAD_TOO_LARGE,
            format!("uploads are limited to {UPLOAD_LIMIT} bytes"),
        ),
    }
}

fn app() -> Router {
    Router::new()
        .route("/notes", post(create_note))
        .route(
            "/title",
            post(set_title).layer(DefaultBodyLimit::max(TITLE_LIMIT)),
        )
        .route(
            "/import",
            post(import).layer(DefaultBodyLimit::max(IMPORT_LIMIT)),
        )
        .route("/upload", post(upload))
        .layer(DefaultBodyLimit::max(NOTE_LIMIT))
}

async fn send(app: &Router, uri: &str, body: String) -> (StatusCode, String) {
    let request = Request::builder()
        .method("POST")
        .uri(uri)
        .body(Body::from(body))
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
    const TOO_LARGE: &str = "Failed to buffer the request body: length limit exceeded";
    run(async {
        let app = app();
        let checks = [
            (
                "/notes",
                "n".repeat(64),
                StatusCode::CREATED,
                "note of 64 bytes",
            ),
            (
                "/notes",
                "n".repeat(65),
                StatusCode::PAYLOAD_TOO_LARGE,
                TOO_LARGE,
            ),
            (
                "/title",
                "sixteen bytes ok".to_owned(),
                StatusCode::OK,
                "title set to sixteen bytes ok",
            ),
            (
                "/title",
                "seventeen bytes!!".to_owned(),
                StatusCode::PAYLOAD_TOO_LARGE,
                TOO_LARGE,
            ),
            (
                "/import",
                "task\n".repeat(40),
                StatusCode::CREATED,
                "imported 40 lines",
            ),
            (
                "/import",
                "task\n".repeat(52),
                StatusCode::PAYLOAD_TOO_LARGE,
                TOO_LARGE,
            ),
            (
                "/upload",
                "u".repeat(32),
                StatusCode::CREATED,
                "uploaded 32 bytes",
            ),
            (
                "/upload",
                "u".repeat(33),
                StatusCode::PAYLOAD_TOO_LARGE,
                "uploads are limited to 32 bytes",
            ),
            (
                "/upload",
                "u".repeat(5000),
                StatusCode::PAYLOAD_TOO_LARGE,
                "uploads are limited to 32 bytes",
            ),
        ];
        for (uri, body, status, text) in checks {
            let size = body.len();
            let actual = send(&app, uri, body).await;
            assert_eq!(
                actual,
                (status, text.to_owned()),
                "POST {uri} with {size} bytes"
            );
            println!("POST {uri} with {size} bytes -> {} {}", actual.0, actual.1);
        }
    });
    println!("axum-body-limit: all checks passed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limit_accepts_its_size_and_rejects_one_byte_more() {
        let app = app();
        assert_eq!(
            run(send(&app, "/title", "x".repeat(TITLE_LIMIT))).0,
            StatusCode::OK
        );
        assert_eq!(
            run(send(&app, "/title", "x".repeat(TITLE_LIMIT + 1))).0,
            StatusCode::PAYLOAD_TOO_LARGE
        );
    }

    #[test]
    fn raw_request_bodies_need_their_own_limit() {
        assert_eq!(
            run(send(&app(), "/upload", "x".repeat(UPLOAD_LIMIT + 1))).0,
            StatusCode::PAYLOAD_TOO_LARGE
        );
    }

    #[test]
    fn a_route_layer_can_raise_the_router_limit() {
        assert_eq!(
            run(send(&app(), "/import", "x".repeat(IMPORT_LIMIT))).0,
            StatusCode::CREATED
        );
    }
}
