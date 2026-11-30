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

type Stock = Arc<Mutex<HashMap<String, u32>>>;

async fn show_stock(State(stock): State<Stock>, Path(item): Path<String>) -> (StatusCode, String) {
    match stock.lock().unwrap().get(&item) {
        Some(count) => (StatusCode::OK, format!("{item}: {count}")),
        None => (StatusCode::NOT_FOUND, format!("no item {item}")),
    }
}

fn main() {
    let stock: Stock = Arc::new(Mutex::new(HashMap::from([("apples".to_owned(), 12)])));
    let app: Router = Router::new()
        .route("/stock/{item}", get(show_stock))
        .with_state(stock);
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        for uri in ["/stock/apples", "/stock/pears"] {
            let request = Request::builder().uri(uri).body(Body::empty()).unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            let status = response.status();
            let body = to_bytes(response.into_body(), 1024).await.unwrap();
            println!("{uri} -> {status} {}", String::from_utf8_lossy(&body));
        }
    });
}
