//! Lab: one table of HTTP cases and one runner. A good table passes the real
//! API and fails every mutant of it, so it would catch those bugs in review.
use axum::{
    body::{to_bytes, Body},
    extract::{Path, State},
    http::{Request, StatusCode},
    routing::get,
    Router,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::runtime::Builder;
use tower::ServiceExt;

/// A deliberate bug the API can be built with. `None` is the real API.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Bug {
    None,
    FallbackIs200,
    ConflictOverwrites,
    DeleteMissingIs204,
    BlankTitleAccepted,
}

const MUTANTS: [Bug; 4] = [
    Bug::FallbackIs200,
    Bug::ConflictOverwrites,
    Bug::DeleteMissingIs204,
    Bug::BlankTitleAccepted,
];

#[derive(Clone)]
struct AppState {
    items: Arc<Mutex<HashMap<u32, String>>>,
    bug: Bug,
}

async fn show(State(state): State<AppState>, Path(id): Path<u32>) -> (StatusCode, String) {
    match state.items.lock().unwrap().get(&id) {
        Some(title) => (StatusCode::OK, title.clone()),
        None => (StatusCode::NOT_FOUND, format!("item {id} not found")),
    }
}

async fn create(
    State(state): State<AppState>,
    Path(id): Path<u32>,
    body: String,
) -> (StatusCode, String) {
    let title = body.trim().to_owned();
    if title.is_empty() && state.bug != Bug::BlankTitleAccepted {
        return (
            StatusCode::BAD_REQUEST,
            "title must not be empty".to_owned(),
        );
    }
    let mut items = state.items.lock().unwrap();
    match items.get(&id) {
        Some(existing) if *existing == title => {
            (StatusCode::OK, format!("item {id} already exists"))
        }
        Some(_) => {
            if state.bug == Bug::ConflictOverwrites {
                items.insert(id, title);
            }
            (
                StatusCode::CONFLICT,
                format!("item {id} has a different title"),
            )
        }
        None => {
            items.insert(id, title);
            (StatusCode::CREATED, format!("created item {id}"))
        }
    }
}

async fn remove(State(state): State<AppState>, Path(id): Path<u32>) -> (StatusCode, String) {
    let removed = state.items.lock().unwrap().remove(&id).is_some();
    if removed || state.bug == Bug::DeleteMissingIs204 {
        (StatusCode::NO_CONTENT, String::new())
    } else {
        (StatusCode::NOT_FOUND, format!("item {id} not found"))
    }
}

async fn not_found(State(state): State<AppState>) -> (StatusCode, &'static str) {
    if state.bug == Bug::FallbackIs200 {
        (StatusCode::OK, "no route")
    } else {
        (StatusCode::NOT_FOUND, "no route")
    }
}

fn app(bug: Bug) -> Router {
    let state = AppState {
        items: Arc::default(),
        bug,
    };
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/items/{id}", get(show).post(create).delete(remove))
        .fallback(not_found)
        .with_state(state)
}

async fn send(app: &Router, method: &str, uri: &str, body: &str) -> (u16, String) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::from(body.to_owned()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status().as_u16();
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

/// One request and the exact answer the contract requires.
struct Case {
    method: &'static str,
    uri: &'static str,
    body: &'static str,
    status: u16,
    expect: &'static str,
}

const fn case(
    method: &'static str,
    uri: &'static str,
    body: &'static str,
    status: u16,
    expect: &'static str,
) -> Case {
    Case {
        method,
        uri,
        body,
        status,
        expect,
    }
}

/// The contract, as a script: the cases run in order against one app, so
/// later cases see what earlier ones stored.
const CASES: &[Case] = &[
    case("GET", "/health", "", 200, "ok"),
    case("GET", "/items/1", "", 404, "item 1 not found"),
    // TODO: add cases until the real API passes and every mutant fails:
    // create, read back, identical retry, conflict (then read again), blank
    // title, delete twice and an unknown path.
];

/// Runs the cases in order against one app and stops at the first case
/// whose status or body differs, naming it in the error.
async fn check(app: &Router, cases: &[Case]) -> Result<(), String> {
    // TODO: send each case in order; on the first status or body mismatch
    // return Err("case N: METHOD URI expected S \"BODY\", got S \"BODY\"").
    todo!("run the table")
}

fn run<F: std::future::Future>(future: F) -> F::Output {
    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(future)
}

fn main() {
    run(async {
        assert!(CASES.len() >= 8, "write at least eight cases");
        if let Err(failure) = check(&app(Bug::None), CASES).await {
            panic!("the real API fails your table: {failure}");
        }
        println!("real API passes all {} cases", CASES.len());
        for bug in MUTANTS {
            match check(&app(bug), CASES).await {
                Ok(()) => panic!("the table does not catch {bug:?}"),
                Err(failure) => println!("{bug:?} caught at {failure}"),
            }
        }
    });
    println!("axum-table-tests: all checks passed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_api_passes_the_table() {
        assert_eq!(run(check(&app(Bug::None), CASES)), Ok(()));
    }

    #[test]
    fn every_mutant_fails_the_table() {
        for bug in MUTANTS {
            assert!(run(check(&app(bug), CASES)).is_err(), "{bug:?} survived");
        }
    }

    #[test]
    fn runner_names_the_failing_case() {
        let cases = [
            case("GET", "/health", "", 200, "ok"),
            case("GET", "/health", "", 500, "ok"),
        ];
        let failure = run(check(&app(Bug::None), &cases)).unwrap_err();
        assert!(failure.starts_with("case 2: GET /health"), "{failure}");
    }
}
