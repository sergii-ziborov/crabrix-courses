use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

enum AuthError {
    MissingToken,
    Forbidden,
}

impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        match self {
            AuthError::MissingToken => (StatusCode::UNAUTHORIZED, "log in first").into_response(),
            AuthError::Forbidden => (StatusCode::FORBIDDEN, "admins only").into_response(),
        }
    }
}

async fn admin(headers: axum::http::HeaderMap) -> Result<&'static str, AuthError> {
    let token = headers
        .get(header::AUTHORIZATION)
        .ok_or(AuthError::MissingToken)?;
    if token != "admin" {
        return Err(AuthError::Forbidden);
    }
    Ok("welcome, admin")
}

fn main() {
    let app: Router = Router::new().route("/admin", get(admin));
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        for token in [None, Some("guest"), Some("admin")] {
            let mut request = Request::builder().uri("/admin");
            if let Some(token) = token {
                request = request.header(header::AUTHORIZATION, token);
            }
            let response = app
                .clone()
                .oneshot(request.body(Body::empty()).unwrap())
                .await
                .unwrap();
            println!("{token:?} -> {}", response.status());
        }
    });
}
