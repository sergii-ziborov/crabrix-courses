use axum::{
    body::{to_bytes, Body},
    extract::FromRequestParts,
    http::{request::Parts, Request, StatusCode},
    routing::get,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

/// The client's name from an `x-client` header, or a 400 before the handler runs.
struct ClientName(String);

impl<S: Send + Sync> FromRequestParts<S> for ClientName {
    type Rejection = (StatusCode, &'static str);

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let value = parts.headers.get("x-client").and_then(|v| v.to_str().ok());
        match value {
            Some(name) if !name.trim().is_empty() => Ok(ClientName(name.trim().to_owned())),
            _ => Err((StatusCode::BAD_REQUEST, "x-client header required")),
        }
    }
}

async fn greet(ClientName(name): ClientName) -> String {
    format!("hello, {name}")
}

fn main() {
    let app: Router = Router::new().route("/greet", get(greet));
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        for client in [Some("ios-app"), None] {
            let mut request = Request::builder().uri("/greet");
            if let Some(client) = client {
                request = request.header("x-client", client);
            }
            let response = app
                .clone()
                .oneshot(request.body(Body::empty()).unwrap())
                .await
                .unwrap();
            let status = response.status();
            let body = to_bytes(response.into_body(), 1024).await.unwrap();
            println!("{client:?} -> {status} {}", String::from_utf8_lossy(&body));
        }
    });
}
