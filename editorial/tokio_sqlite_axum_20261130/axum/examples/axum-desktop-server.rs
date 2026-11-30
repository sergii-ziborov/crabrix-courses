// DESKTOP ONLY. Needs axum default features and tokio with
// macros, rt-multi-thread, net and signal. Not for the phone.
use axum::{routing::get, Router};

fn app() -> Router {
    Router::new().route("/health", get(|| async { "ok" }))
}

#[tokio::main]
async fn main() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .expect("port 3000 is free");
    println!("listening on http://{}", listener.local_addr().unwrap());
    axum::serve(listener, app())
        .with_graceful_shutdown(async {
            tokio::signal::ctrl_c().await.ok();
        })
        .await
        .unwrap();
}
