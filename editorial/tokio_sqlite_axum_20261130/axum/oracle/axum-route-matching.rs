//! Cross-checks the std-v1 route-matching harness against real Axum 0.8.9:
//! every harness case is sent to a Router built from the same route table.
use axum::{
    body::{to_bytes, Body},
    extract::{rejection::RawPathParamsRejection, RawPathParams},
    http::{Method, Request},
    routing::{on, MethodFilter},
    Router,
};
use tower::ServiceExt;

async fn echo(params: Result<RawPathParams, RawPathParamsRejection>) -> String {
    match params {
        Ok(params) => params
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("&"),
        Err(_) => String::new(),
    }
}

fn main() {
    let routes = [
        ("GET", "/tasks"),
        ("POST", "/tasks"),
        ("GET", "/tasks/{id}"),
        ("DELETE", "/tasks/{id}"),
        ("GET", "/tasks/new"),
        ("GET", "/users/{user}/tasks/{id}"),
        ("GET", "/files/{*path}"),
    ];
    let mut app = Router::new();
    let mut seen: Vec<&str> = Vec::new();
    for (_, pattern) in routes {
        if seen.contains(&pattern) {
            continue;
        }
        seen.push(pattern);
        let mut filter: Option<MethodFilter> = None;
        for (method, p) in routes {
            if p == pattern {
                let f =
                    MethodFilter::try_from(Method::from_bytes(method.as_bytes()).unwrap()).unwrap();
                filter = Some(match filter {
                    Some(old) => old.or(f),
                    None => f,
                });
            }
        }
        app = app.route(pattern, on(filter.unwrap(), echo));
    }
    let cases: [(&str, &str, u16, &str); 11] = [
        ("GET", "/tasks/42", 200, "id=42"),
        ("GET", "/tasks?limit=5", 200, ""),
        ("GET", "/tasks/new", 200, ""),
        ("POST", "/tasks/new", 405, ""),
        ("PUT", "/tasks/42", 405, ""),
        ("GET", "/tasks/", 404, ""),
        ("GET", "/users/ann/tasks/7", 200, "user=ann&id=7"),
        ("GET", "/files/docs/a.txt", 200, "path=docs/a.txt"),
        ("GET", "/files/", 404, ""),
        ("HEAD", "/tasks/9", 200, ""),
        ("GET", "/Tasks", 404, ""),
    ];
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(async {
            for (method, uri, status, body) in cases {
                let request = Request::builder()
                    .method(method)
                    .uri(uri)
                    .body(Body::empty())
                    .unwrap();
                let response = app.clone().oneshot(request).await.unwrap();
                assert_eq!(response.status().as_u16(), status, "{method} {uri}");
                let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
                // HEAD responses carry no body; their captures are checked through GET.
                if method != "HEAD" {
                    assert_eq!(&bytes[..], body.as_bytes(), "{method} {uri}");
                }
            }
            let empty = Router::new()
                .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(empty.status().as_u16(), 404);
        });
    println!("axum-route-matching oracle: real Axum agrees with all 12 harness cases");
}
