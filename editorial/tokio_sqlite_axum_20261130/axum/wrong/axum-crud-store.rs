//! Lab: a complete in-memory CRUD resource with server-assigned ids,
//! 201 with a location, 204 on delete, 404 and 409, all under one lock.
use axum::{
    body::{to_bytes, Body},
    extract::{Path, State},
    http::{header, Request, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use tokio::runtime::Builder;
use tower::ServiceExt;

#[derive(Default)]
struct Store {
    /// The last id handed out. Ids are never reused, even after a delete.
    last_id: u32,
    notes: BTreeMap<u32, String>,
}

impl Store {
    /// True when another note (not `except`) already has this title.
    fn title_taken(&self, title: &str, except: Option<u32>) -> bool {
        self.notes
            .iter()
            .any(|(id, existing)| existing == title && Some(*id) != except)
    }
}

type Shared = Arc<Mutex<Store>>;

enum ApiError {
    Blank,
    NotFound(u32),
    Duplicate(String),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match self {
            ApiError::Blank => (
                StatusCode::BAD_REQUEST,
                "title must not be empty".to_owned(),
            )
                .into_response(),
            ApiError::NotFound(id) => {
                (StatusCode::NOT_FOUND, format!("note {id} not found")).into_response()
            }
            ApiError::Duplicate(title) => (
                StatusCode::CONFLICT,
                format!("a note titled {title} already exists"),
            )
                .into_response(),
        }
    }
}

fn clean(body: &str) -> Result<String, ApiError> {
    let title = body.trim();
    if title.is_empty() {
        return Err(ApiError::Blank);
    }
    Ok(title.to_owned())
}

/// GET /notes: one `ID: TITLE` line per note, in id order.
async fn list(State(store): State<Shared>) -> String {
    let store = store.lock().unwrap();
    let lines: Vec<String> = store
        .notes
        .iter()
        .map(|(id, title)| format!("{id}: {title}"))
        .collect();
    lines.join("\n")
}

/// GET /notes/{id}: 200 with the title, or 404.
async fn show(State(store): State<Shared>, Path(id): Path<u32>) -> Result<String, ApiError> {
    let store = store.lock().unwrap();
    store.notes.get(&id).cloned().ok_or(ApiError::NotFound(id))
}

/// POST /notes: 400 blank, 409 duplicate title, otherwise the next id,
/// 201 with `location: /notes/ID` and the id as the body.
async fn create(State(store): State<Shared>, body: String) -> Result<Response, ApiError> {
    let title = clean(&body)?;
    let mut store = store.lock().unwrap();
    if store.title_taken(&title, None) {
        return Err(ApiError::Duplicate(title));
    }
    // Derives the id from the current count, so a delete frees an id.
    let id = store.notes.len() as u32 + 1;
    store.last_id = id;
    store.notes.insert(id, title);
    let location = [(header::LOCATION, format!("/notes/{id}"))];
    Ok((StatusCode::CREATED, location, id.to_string()).into_response())
}

/// PUT /notes/{id}: 400 blank, 404 unknown id, 409 when another note has
/// the title; otherwise replace it and answer 200 `updated note ID`.
async fn update(
    State(store): State<Shared>,
    Path(id): Path<u32>,
    body: String,
) -> Result<String, ApiError> {
    let title = clean(&body)?;
    let mut store = store.lock().unwrap();
    if !store.notes.contains_key(&id) {
        return Err(ApiError::NotFound(id));
    }
    if store.title_taken(&title, Some(id)) {
        return Err(ApiError::Duplicate(title));
    }
    store.notes.insert(id, title);
    Ok(format!("updated note {id}"))
}

/// DELETE /notes/{id}: 204 when it existed, 404 otherwise.
async fn remove(State(store): State<Shared>, Path(id): Path<u32>) -> Result<StatusCode, ApiError> {
    match store.lock().unwrap().notes.remove(&id) {
        Some(_) => Ok(StatusCode::NO_CONTENT),
        None => Err(ApiError::NotFound(id)),
    }
}

fn app(store: Shared) -> Router {
    Router::new()
        .route("/notes", get(list).post(create))
        .route("/notes/{id}", get(show).put(update).delete(remove))
        .with_state(store)
}

/// Status, the location header and the body text.
async fn send(app: &Router, method: &str, uri: &str, body: &str) -> (u16, String, String) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::from(body.to_owned()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status().as_u16();
    let location = response
        .headers()
        .get(header::LOCATION)
        .map(|value| value.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    (status, location, String::from_utf8(bytes.to_vec()).unwrap())
}

fn run<F: std::future::Future>(future: F) -> F::Output {
    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(future)
}

fn main() {
    let store = Shared::default();
    run(async {
        let app = app(store.clone());
        let script = [
            ("GET", "/notes", "", 200, "", ""),
            ("POST", "/notes", "buy milk", 201, "/notes/1", "1"),
            ("POST", "/notes", "  call Ann \n", 201, "/notes/2", "2"),
            (
                "POST",
                "/notes",
                "buy milk",
                409,
                "",
                "a note titled buy milk already exists",
            ),
            ("POST", "/notes", "   ", 400, "", "title must not be empty"),
            ("GET", "/notes", "", 200, "", "1: buy milk\n2: call Ann"),
            ("PUT", "/notes/2", "call Bob", 200, "", "updated note 2"),
            ("PUT", "/notes/2", "call Bob", 200, "", "updated note 2"),
            (
                "PUT",
                "/notes/1",
                "call Bob",
                409,
                "",
                "a note titled call Bob already exists",
            ),
            ("PUT", "/notes/7", "anything", 404, "", "note 7 not found"),
            ("DELETE", "/notes/1", "", 204, "", ""),
            ("DELETE", "/notes/1", "", 404, "", "note 1 not found"),
            ("GET", "/notes/1", "", 404, "", "note 1 not found"),
            ("POST", "/notes", "water plants", 201, "/notes/3", "3"),
            ("GET", "/notes", "", 200, "", "2: call Bob\n3: water plants"),
            ("PATCH", "/notes/2", "x", 405, "", ""),
        ];
        for (step, (method, uri, body, status, location, text)) in script.into_iter().enumerate() {
            let actual = send(&app, method, uri, body).await;
            let expected = (status, location.to_owned(), text.to_owned());
            assert_eq!(
                actual,
                expected,
                "step {}: {method} {uri} {body:?}",
                step + 1
            );
            println!(
                "{method} {uri} -> {} {}",
                actual.0,
                actual.2.replace('\n', " | ")
            );
        }
    });
    let store = store.lock().unwrap();
    assert_eq!(store.notes.len(), 2, "notes 2 and 3 remain");
    assert_eq!(store.last_id, 3, "three ids were handed out");
    println!("axum-crud-store: all checks passed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_answers_201_with_a_location() {
        let actual = run(send(&app(Shared::default()), "POST", "/notes", "plan"));
        assert_eq!(actual, (201, "/notes/1".to_owned(), "1".to_owned()));
    }

    #[test]
    fn deleted_ids_are_never_reused() {
        let app = app(Shared::default());
        run(async {
            send(&app, "POST", "/notes", "a").await;
            send(&app, "POST", "/notes", "b").await;
            assert_eq!(send(&app, "DELETE", "/notes/1", "").await.0, 204);
            assert_eq!(send(&app, "POST", "/notes", "c").await.2, "3");
            assert_eq!(send(&app, "GET", "/notes/2", "").await.2, "b");
        });
    }

    #[test]
    fn renaming_onto_another_title_is_409_and_changes_nothing() {
        let store = Shared::default();
        let app = app(store.clone());
        run(async {
            send(&app, "POST", "/notes", "a").await;
            send(&app, "POST", "/notes", "b").await;
            assert_eq!(send(&app, "PUT", "/notes/2", "a").await.0, 409);
        });
        assert_eq!(store.lock().unwrap().notes[&2], "b");
    }
}
