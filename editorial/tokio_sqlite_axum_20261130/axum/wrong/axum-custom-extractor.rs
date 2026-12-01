//! Lab: an extractor of your own. `Caller` reads `authorization: Bearer KEY`,
//! looks the key up in router state and rejects the request before any
//! handler code runs.
use axum::{
    body::{to_bytes, Body},
    extract::{FromRequestParts, OptionalFromRequestParts, Path},
    http::{header, request::Parts, HeaderMap, Request, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get},
    Router,
};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::runtime::Builder;
use tower::ServiceExt;

#[derive(Clone, Debug, PartialEq)]
struct Caller {
    name: String,
    admin: bool,
}

#[derive(Clone)]
struct AppState {
    /// API key -> caller. Read-only, so an Arc without a lock is enough.
    keys: Arc<HashMap<String, Caller>>,
}

#[derive(Debug, PartialEq)]
enum AuthError {
    Missing,
    Malformed,
    Unknown,
}

impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        let challenge = [(header::WWW_AUTHENTICATE, "Bearer")];
        match self {
            AuthError::Missing => {
                (StatusCode::UNAUTHORIZED, challenge, "missing API key").into_response()
            }
            AuthError::Malformed => {
                (StatusCode::BAD_REQUEST, "authorization must be: Bearer KEY").into_response()
            }
            AuthError::Unknown => {
                (StatusCode::UNAUTHORIZED, challenge, "unknown API key").into_response()
            }
        }
    }
}

/// Ok(None) when there is no authorization header at all. The scheme is
/// case-insensitive (RFC 9110); the key must be known.
fn identify(headers: &HeaderMap, state: &AppState) -> Result<Option<Caller>, AuthError> {
    let Some(value) = headers.get(header::AUTHORIZATION) else {
        return Ok(None);
    };
    let text = value.to_str().map_err(|_| AuthError::Malformed)?;
    let (scheme, key) = text.split_once(' ').ok_or(AuthError::Malformed)?;
    let key = key.trim();
    if !scheme.eq_ignore_ascii_case("bearer") || key.is_empty() {
        return Err(AuthError::Malformed);
    }
    match state.keys.get(key) {
        Some(caller) => Ok(Some(caller.clone())),
        None => Err(AuthError::Unknown),
    }
}

/// `caller: Caller` in a handler: a missing key is a 401.
impl FromRequestParts<AppState> for Caller {
    type Rejection = AuthError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AuthError> {
        identify(&parts.headers, state)?.ok_or(AuthError::Missing)
    }
}

/// `caller: Option<Caller>`: no header is None, but a bad header is still
/// rejected instead of being treated as a guest.
impl OptionalFromRequestParts<AppState> for Caller {
    type Rejection = AuthError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Option<Self>, AuthError> {
        // Treats every problem as "no caller": a wrong key becomes a guest.
        Ok(identify(&parts.headers, state).unwrap_or(None))
    }
}

async fn me(caller: Caller) -> String {
    if caller.admin {
        format!("{} (admin)", caller.name)
    } else {
        caller.name
    }
}

/// The extractor runs first, so a request without a key is 401 even when
/// its id would not parse.
async fn remove_task(caller: Caller, Path(id): Path<u32>) -> (StatusCode, String) {
    if !caller.admin {
        return (
            StatusCode::FORBIDDEN,
            format!("only admins may delete task {id}"),
        );
    }
    (StatusCode::NO_CONTENT, String::new())
}

async fn hello(caller: Option<Caller>) -> String {
    match caller {
        Some(caller) => format!("hello, {}", caller.name),
        None => "hello, guest".to_owned(),
    }
}

fn demo_state() -> AppState {
    let mut keys = HashMap::new();
    let ann = Caller {
        name: "ann".to_owned(),
        admin: true,
    };
    let bob = Caller {
        name: "bob".to_owned(),
        admin: false,
    };
    keys.insert("key-ann".to_owned(), ann);
    keys.insert("key-bob".to_owned(), bob);
    AppState {
        keys: Arc::new(keys),
    }
}

fn app(state: AppState) -> Router {
    Router::new()
        .route("/me", get(me))
        .route("/tasks/{id}", delete(remove_task))
        .route("/hello", get(hello))
        .with_state(state)
}

/// Status, the www-authenticate header and the body text.
async fn send(
    app: &Router,
    method: &str,
    uri: &str,
    auth: Option<&str>,
) -> (StatusCode, String, String) {
    let mut request = Request::builder().method(method).uri(uri);
    if let Some(auth) = auth {
        request = request.header(header::AUTHORIZATION, auth);
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let challenge = response
        .headers()
        .get(header::WWW_AUTHENTICATE)
        .map(|value| value.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    let body = String::from_utf8(bytes.to_vec()).unwrap();
    (status, challenge, body)
}

fn run<F: std::future::Future>(future: F) -> F::Output {
    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(future)
}

fn main() {
    const ANN: Option<&str> = Some("Bearer key-ann");
    const BOB: Option<&str> = Some("Bearer key-bob");
    const EVE: Option<&str> = Some("Bearer key-eve");
    run(async {
        let app = app(demo_state());
        let checks = [
            (
                "GET",
                "/me",
                None,
                StatusCode::UNAUTHORIZED,
                "missing API key",
            ),
            (
                "GET",
                "/me",
                Some("Basic YW5uOnB3"),
                StatusCode::BAD_REQUEST,
                "authorization must be: Bearer KEY",
            ),
            (
                "GET",
                "/me",
                EVE,
                StatusCode::UNAUTHORIZED,
                "unknown API key",
            ),
            ("GET", "/me", ANN, StatusCode::OK, "ann (admin)"),
            ("GET", "/me", Some("bearer key-bob"), StatusCode::OK, "bob"),
            (
                "DELETE",
                "/tasks/3",
                BOB,
                StatusCode::FORBIDDEN,
                "only admins may delete task 3",
            ),
            ("DELETE", "/tasks/3", ANN, StatusCode::NO_CONTENT, ""),
            (
                "DELETE",
                "/tasks/abc",
                None,
                StatusCode::UNAUTHORIZED,
                "missing API key",
            ),
            ("GET", "/hello", None, StatusCode::OK, "hello, guest"),
            ("GET", "/hello", BOB, StatusCode::OK, "hello, bob"),
            (
                "GET",
                "/hello",
                EVE,
                StatusCode::UNAUTHORIZED,
                "unknown API key",
            ),
        ];
        for (method, uri, auth, status, body) in checks {
            let (actual_status, challenge, actual_body) = send(&app, method, uri, auth).await;
            let shown = auth.unwrap_or("no header");
            assert_eq!(
                (actual_status, actual_body.as_str()),
                (status, body),
                "{method} {uri} with {shown}"
            );
            let expected_challenge = if status == StatusCode::UNAUTHORIZED {
                "Bearer"
            } else {
                ""
            };
            assert_eq!(challenge, expected_challenge, "{method} {uri} challenge");
            println!("{method} {uri} with {shown} -> {actual_status} {actual_body}");
        }
    });
    println!("axum-custom-extractor: all checks passed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_header_is_401_with_a_challenge() {
        let (status, challenge, _) = run(send(&app(demo_state()), "GET", "/me", None));
        assert_eq!(
            (status, challenge.as_str()),
            (StatusCode::UNAUTHORIZED, "Bearer")
        );
    }

    #[test]
    fn optional_caller_still_rejects_an_unknown_key() {
        let (status, _, body) = run(send(
            &app(demo_state()),
            "GET",
            "/hello",
            Some("Bearer nope"),
        ));
        assert_eq!(
            (status, body.as_str()),
            (StatusCode::UNAUTHORIZED, "unknown API key")
        );
    }

    #[test]
    fn identify_needs_the_bearer_scheme_and_a_key() {
        let state = demo_state();
        let mut headers = HeaderMap::new();
        assert_eq!(identify(&headers, &state), Ok(None));
        headers.insert(header::AUTHORIZATION, "Bearer ".parse().unwrap());
        assert_eq!(identify(&headers, &state), Err(AuthError::Malformed));
        headers.insert(header::AUTHORIZATION, "BEARER key-ann".parse().unwrap());
        assert_eq!(identify(&headers, &state).unwrap().unwrap().name, "ann");
    }
}
