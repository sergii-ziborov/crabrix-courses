use axum::{
    body::{to_bytes, Body},
    extract::Path,
    http::Request,
    routing::post,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

// Path captures are parsed in route order; the body extractor goes last.
async fn annotate(Path((isbn, page)): Path<(String, u16)>, note: String) -> String {
    format!("{isbn} p.{page}: {note}")
}

fn main() {
    let app: Router = Router::new().route("/books/{isbn}/pages/{page}", post(annotate));
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        for uri in ["/books/978-1/pages/12", "/books/978-1/pages/twelve"] {
            let request = Request::builder()
                .method("POST")
                .uri(uri)
                .body(Body::from("great example"))
                .unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            let status = response.status();
            let body = to_bytes(response.into_body(), 1024).await.unwrap();
            println!("{uri} -> {status} {}", String::from_utf8_lossy(&body));
        }
    });
}
