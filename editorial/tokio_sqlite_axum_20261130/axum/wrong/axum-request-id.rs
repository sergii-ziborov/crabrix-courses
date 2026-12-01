//! Lab: two middleware functions with shared state. One gives every request
//! an id and hands it to handlers through request extensions; the other
//! writes an access-log line for every response, including rejections.
use axum::{
    body::{to_bytes, Body},
    extract::{Path, Request, State},
    http::{HeaderValue, StatusCode},
    middleware::{self, Next},
    response::Response,
    routing::get,
    Extension, Router,
};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use tokio::runtime::Builder;
use tower::ServiceExt;

#[derive(Clone, Debug)]
struct RequestId(String);

#[derive(Clone, Default)]
struct Telemetry {
    issued: Arc<AtomicU32>,
    log: Arc<Mutex<Vec<String>>>,
}

/// A client's own id is kept when it is 1 to 32 letters, digits or '-'.
fn acceptable(id: &str) -> bool {
    (1..=32).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// Reuses an acceptable incoming `x-request-id` or issues `req-N`, stores
/// it in the request extensions and echoes it on the response.
async fn assign_id(
    State(telemetry): State<Telemetry>,
    mut request: Request,
    next: Next,
) -> Response {
    let incoming = request
        .headers()
        .get("x-request-id")
        .and_then(|value| value.to_str().ok())
        .filter(|id| acceptable(id))
        .map(str::to_owned);
    let id = incoming.unwrap_or_else(|| {
        let number = telemetry.issued.fetch_add(1, Ordering::Relaxed) + 1;
        format!("req-{number}")
    });
    request.extensions_mut().insert(RequestId(id.clone()));
    let mut response = next.run(request).await;
    let value = HeaderValue::from_str(&id).unwrap();
    response.headers_mut().insert("x-request-id", value);
    response
}

/// Appends `METHOD PATH STATUS id=ID` after the inner stack has answered.
async fn access_log(State(telemetry): State<Telemetry>, request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let id = match request.extensions().get::<RequestId>() {
        Some(RequestId(id)) => id.clone(),
        None => "-".to_owned(),
    };
    let response = next.run(request).await;
    let line = format!("{method} {path} {} id={id}", response.status().as_u16());
    telemetry.log.lock().unwrap().push(line);
    response
}

async fn show_task(Path(id): Path<u32>, Extension(request): Extension<RequestId>) -> String {
    format!("task {id} (request {})", request.0)
}

async fn not_found() -> (StatusCode, &'static str) {
    (StatusCode::NOT_FOUND, "no such page")
}

fn routes() -> Router {
    Router::new()
        .route("/tasks/{id}", get(show_task))
        .fallback(not_found)
}

/// The last layer is the outermost: assign_id runs first, so access_log
/// (inside it) already finds the id in the extensions.
fn app(telemetry: Telemetry) -> Router {
    // access_log is now outermost and runs before any id is assigned.
    routes()
        .layer(middleware::from_fn_with_state(telemetry.clone(), assign_id))
        .layer(middleware::from_fn_with_state(telemetry, access_log))
}

/// Status, the x-request-id response header and the body text.
async fn send(app: &Router, uri: &str, id: Option<&str>) -> (u16, String, String) {
    let mut request = Request::builder().uri(uri);
    if let Some(id) = id {
        request = request.header("x-request-id", id);
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status().as_u16();
    let echoed = response
        .headers()
        .get("x-request-id")
        .map(|value| value.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    (status, echoed, String::from_utf8(bytes.to_vec()).unwrap())
}

fn run<F: std::future::Future>(future: F) -> F::Output {
    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(future)
}

fn main() {
    let telemetry = Telemetry::default();
    let too_long = "x".repeat(40);
    run(async {
        let app = app(telemetry.clone());
        let checks = [
            ("/tasks/7", None, 200, "req-1", "task 7 (request req-1)"),
            (
                "/tasks/8",
                Some("abc-123"),
                200,
                "abc-123",
                "task 8 (request abc-123)",
            ),
            (
                "/tasks/9",
                Some("has space"),
                200,
                "req-2",
                "task 9 (request req-2)",
            ),
            (
                "/tasks/9",
                Some(too_long.as_str()),
                200,
                "req-3",
                "task 9 (request req-3)",
            ),
            (
                "/tasks/abc",
                None,
                400,
                "req-4",
                "Invalid URL: Cannot parse `abc` to a `u32`",
            ),
            ("/missing", None, 404, "req-5", "no such page"),
        ];
        for (uri, sent, status, echoed, body) in checks {
            let actual = send(&app, uri, sent).await;
            let expected = (status, echoed.to_owned(), body.to_owned());
            assert_eq!(actual, expected, "GET {uri} with id {sent:?}");
            println!("GET {uri} -> {} x-request-id: {}", actual.0, actual.1);
        }
    });
    let log = telemetry.log.lock().unwrap().clone();
    let expected = [
        "GET /tasks/7 200 id=req-1",
        "GET /tasks/8 200 id=abc-123",
        "GET /tasks/9 200 id=req-2",
        "GET /tasks/9 200 id=req-3",
        "GET /tasks/abc 400 id=req-4",
        "GET /missing 404 id=req-5",
    ];
    assert_eq!(
        log, expected,
        "one access-log line per request, with its id"
    );
    for line in &log {
        println!("log: {line}");
    }
    println!("axum-request-id: all checks passed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_issued_in_order_and_echoed() {
        let app = app(Telemetry::default());
        run(async {
            assert_eq!(send(&app, "/tasks/1", None).await.1, "req-1");
            assert_eq!(send(&app, "/tasks/2", None).await.1, "req-2");
        });
    }

    #[test]
    fn the_log_sees_the_id_because_assign_id_is_outermost() {
        let telemetry = Telemetry::default();
        run(send(&app(telemetry.clone()), "/nowhere", None));
        assert_eq!(
            *telemetry.log.lock().unwrap(),
            ["GET /nowhere 404 id=req-1"]
        );
    }

    #[test]
    fn without_the_middleware_the_extension_is_missing_and_the_answer_is_500() {
        let (status, _, body) = run(send(&routes(), "/tasks/1", None));
        assert_eq!(status, 500);
        assert!(body.starts_with("Missing request extension"), "{body}");
    }
}
