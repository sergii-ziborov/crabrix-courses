//! Lab: share one counter between handlers and cloned routers with `State`.
use axum::{
    body::{to_bytes, Body},
    extract::State,
    http::{Request, StatusCode},
    routing::get,
    Router,
};
use std::sync::{Arc, Mutex};
use tokio::runtime::Builder;
use tower::ServiceExt;

/// Cloned into every handler call; the clones share the same counter.
#[derive(Clone)]
struct AppState {
    visits: Arc<Mutex<u64>>,
    greeting: Arc<str>,
}

impl AppState {
    fn new(greeting: &str) -> Self {
        AppState {
            visits: Arc::new(Mutex::new(0)),
            greeting: Arc::from(greeting),
        }
    }
}

async fn record_visit(State(state): State<AppState>) -> String {
    // Copies the number out of the lock: the increment is never stored.
    let mut visits = *state.visits.lock().unwrap();
    visits += 1;
    visits.to_string()
}

async fn count_visits(State(state): State<AppState>) -> String {
    state.visits.lock().unwrap().to_string()
}

async fn greet(State(state): State<AppState>) -> String {
    state.greeting.to_string()
}

fn app(state: AppState) -> Router {
    Router::new()
        .route("/visits", get(count_visits).post(record_visit))
        .route("/greeting", get(greet))
        .with_state(state)
}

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
        let state = AppState::new("hello from shared state");
        let other = app(AppState::new("other"));
        let app = app(state.clone());
        let ok = |text: &str| (StatusCode::OK, text.to_owned());
        assert_eq!(send(&app, "GET", "/visits").await, ok("0"));
        for expected in ["1", "2", "3"] {
            assert_eq!(send(&app, "POST", "/visits").await, ok(expected));
        }
        // A second Router built from a clone of the same state sees the same counter.
        let twin = app.clone();
        assert_eq!(send(&twin, "POST", "/visits").await, ok("4"));
        assert_eq!(*state.visits.lock().unwrap(), 4);
        // A router with its own fresh state starts from zero.
        assert_eq!(send(&other, "GET", "/visits").await, ok("0"));
        assert_eq!(
            send(&app, "GET", "/greeting").await,
            ok("hello from shared state")
        );
        println!("visits recorded: {}", send(&app, "GET", "/visits").await.1);
    });
    println!("axum-shared-state: all checks passed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posts_increment_and_get_reads() {
        let app = app(AppState::new("hi"));
        run(async {
            send(&app, "POST", "/visits").await;
            send(&app, "POST", "/visits").await;
            assert_eq!(send(&app, "GET", "/visits").await.1, "2");
        });
    }

    #[test]
    fn separate_states_do_not_share_counts() {
        let first = app(AppState::new("a"));
        let second = app(AppState::new("b"));
        run(async {
            send(&first, "POST", "/visits").await;
            assert_eq!(send(&second, "GET", "/visits").await.1, "0");
        });
    }
}
