//! Lab: write the in-memory request helper that both main and the
//! `cargo test` tests use.
use axum::{
    body::{to_bytes, Body},
    extract::{Path, State},
    http::{Request, StatusCode},
    routing::get,
    Router,
};
use std::sync::{Arc, Mutex};
use tokio::runtime::Builder;
use tower::ServiceExt;

type Notes = Arc<Mutex<Vec<String>>>;

async fn count(State(notes): State<Notes>) -> String {
    notes.lock().unwrap().len().to_string()
}

async fn add(State(notes): State<Notes>, text: String) -> (StatusCode, String) {
    let mut notes = notes.lock().unwrap();
    notes.push(text);
    (StatusCode::CREATED, format!("note {}", notes.len()))
}

async fn read(State(notes): State<Notes>, Path(n): Path<usize>) -> (StatusCode, String) {
    match n
        .checked_sub(1)
        .and_then(|i| notes.lock().unwrap().get(i).cloned())
    {
        Some(text) => (StatusCode::OK, text),
        None => (StatusCode::NOT_FOUND, format!("note {n} not found")),
    }
}

/// The application under test. It is complete; the lab is `send`.
fn app(notes: Notes) -> Router {
    Router::new()
        .route("/notes", get(count).post(add))
        .route("/notes/{n}", get(read))
        .with_state(notes)
}

/// Builds a request from method, URI and body text, sends it through a
/// clone of the router with `oneshot`, and returns status and body text.
async fn send(app: &Router, method: &str, uri: &str, body: &str) -> (StatusCode, String) {
    let request = Request::builder()
        // Forgets the method: every request is sent as GET.
        .uri(uri)
        .body(Body::from(body.to_owned()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

/// `#[tokio::test]` needs Tokio's macros feature; this profile builds the
/// current-thread runtime by hand instead.
fn run<F: std::future::Future>(future: F) -> F::Output {
    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(future)
}

fn main() {
    let app = app(Notes::default());
    run(async {
        let steps = [
            ("GET", "/notes", "", StatusCode::OK, "0"),
            ("POST", "/notes", "buy milk", StatusCode::CREATED, "note 1"),
            ("POST", "/notes", "call Ana", StatusCode::CREATED, "note 2"),
            ("GET", "/notes/2", "", StatusCode::OK, "call Ana"),
            (
                "GET",
                "/notes/3",
                "",
                StatusCode::NOT_FOUND,
                "note 3 not found",
            ),
            (
                "GET",
                "/notes/0",
                "",
                StatusCode::NOT_FOUND,
                "note 0 not found",
            ),
            ("GET", "/notes", "", StatusCode::OK, "2"),
        ];
        for (method, uri, body, status, text) in steps {
            let actual = send(&app, method, uri, body).await;
            assert_eq!(actual, (status, text.to_owned()), "{method} {uri}");
            println!("{method} {uri} -> {} {}", actual.0, actual.1);
        }
    });
    println!("axum-oneshot-tests: all checks passed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_store_counts_zero() {
        let actual = run(send(&app(Notes::default()), "GET", "/notes", ""));
        assert_eq!(actual, (StatusCode::OK, "0".to_owned()));
    }

    #[test]
    fn post_then_read_back() {
        let app = app(Notes::default());
        run(async {
            assert_eq!(
                send(&app, "POST", "/notes", "hello").await.0,
                StatusCode::CREATED
            );
            assert_eq!(send(&app, "GET", "/notes/1", "").await.1, "hello");
        });
    }

    #[test]
    fn unknown_note_is_404() {
        let (status, _) = run(send(&app(Notes::default()), "GET", "/notes/7", ""));
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[test]
    fn each_test_gets_fresh_state() {
        // Tests run in any order; nothing leaks from post_then_read_back.
        let actual = run(send(&app(Notes::default()), "GET", "/notes/1", ""));
        assert_eq!(actual.0, StatusCode::NOT_FOUND);
    }
}
