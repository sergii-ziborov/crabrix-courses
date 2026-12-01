use axum::{
    body::{to_bytes, Body},
    extract::RawQuery,
    http::Request,
    routing::get,
    Router,
};
use tokio::runtime::Builder;
use tower::ServiceExt;

// RawQuery hands over the text after `?`, undecoded, or None without a `?`.
async fn pairs(RawQuery(raw): RawQuery) -> String {
    let Some(raw) = raw else {
        return "no query".to_owned();
    };
    let found: Vec<String> = raw
        .split('&')
        .filter(|piece| !piece.is_empty())
        .map(|piece| match piece.split_once('=') {
            Some((key, value)) => format!("{key}={value:?}"),
            None => format!("{piece} without a value"),
        })
        .collect();
    found.join(" | ")
}

fn main() {
    let app: Router = Router::new().route("/echo", get(pairs));
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        for uri in ["/echo", "/echo?b=2&a=1", "/echo?q=new+york&flag&"] {
            let request = Request::builder().uri(uri).body(Body::empty()).unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            let body = to_bytes(response.into_body(), 1024).await.unwrap();
            println!("{uri} -> {}", String::from_utf8_lossy(&body));
        }
    });
}
