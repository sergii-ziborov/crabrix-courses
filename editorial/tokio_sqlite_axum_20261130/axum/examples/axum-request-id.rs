use axum::{
    body::{to_bytes, Body},
    extract::Request,
    middleware::{self, Next},
    response::Response,
    routing::get,
    Extension, Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

#[derive(Clone)]
struct Locale(&'static str);

// Middleware decides something once and hands it to handlers as an extension.
async fn pick_locale(mut request: Request, next: Next) -> Response {
    let german = request.uri().path().starts_with("/de/");
    request
        .extensions_mut()
        .insert(Locale(if german { "de" } else { "en" }));
    next.run(request).await
}

async fn greet(Extension(Locale(locale)): Extension<Locale>) -> &'static str {
    if locale == "de" {
        "Hallo"
    } else {
        "Hello"
    }
}

fn main() {
    let app: Router = Router::new()
        .route("/de/greet", get(greet))
        .route("/greet", get(greet))
        .layer(middleware::from_fn(pick_locale));
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        for uri in ["/greet", "/de/greet"] {
            let request = Request::builder().uri(uri).body(Body::empty()).unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            let body = to_bytes(response.into_body(), 1024).await.unwrap();
            println!("{uri} -> {}", String::from_utf8_lossy(&body));
        }
    });
}
