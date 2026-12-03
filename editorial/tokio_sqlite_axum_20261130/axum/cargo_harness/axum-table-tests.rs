//! Crabrix's own check of `axum-table-tests` (cargo-harness-v1). The app
//! compiles it as `src/crabrix_check.rs` beside the learner's code and runs
//! it after the learner's `main`. The lab is the learner's `CASES` table and
//! `check` runner, so the check builds its own copy of the API and of the
//! four mutants, runs `CASES` against them with a runner of its own, and
//! calls the learner's `check` on tables it wrote. It trusts nothing that
//! `main` printed. Macros are called by their `::std` path, so a
//! `macro_rules!` in the learner's file cannot replace them.
use super::*;

/// Scheduler turns one request may take before the check gives up.
const TURNS: usize = 1_000;

fn block<F: ::std::future::Future>(future: F) -> F::Output {
    ::tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("crabrix check: the runtime could not start")
        .block_on(future)
}

/// Polls `future` once per scheduler turn and fails after `TURNS` turns, so a
/// handler or runner that never finishes fails the check instead of hanging.
async fn within<F: ::std::future::Future>(what: &str, future: F) -> F::Output {
    let mut future = ::std::pin::pin!(future);
    for _ in 0..TURNS {
        let poll = ::std::future::poll_fn(|cx| {
            ::std::task::Poll::Ready(::std::future::Future::poll(future.as_mut(), cx))
        })
        .await;
        if let ::std::task::Poll::Ready(output) = poll {
            return output;
        }
        ::tokio::task::yield_now().await;
    }
    ::std::panic!("crabrix check: {what} did not finish within {TURNS} scheduler turns");
}

/// The contract's API and its four mutants, written independently of the
/// learner's `app`, so the table is judged against the specified behaviour.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Variant {
    Real,
    FallbackIs200,
    ConflictOverwrites,
    DeleteMissingIs204,
    BlankTitleAccepted,
}

const MUTATIONS: [Variant; 4] = [
    Variant::FallbackIs200,
    Variant::ConflictOverwrites,
    Variant::DeleteMissingIs204,
    Variant::BlankTitleAccepted,
];

type Items =
    ::std::sync::Arc<::std::sync::Mutex<::std::collections::HashMap<u32, ::std::string::String>>>;
type Answer = (::axum::http::StatusCode, ::std::string::String);
type Extracted = ::axum::extract::State<(Items, Variant)>;

fn items(
    state: &Items,
) -> ::std::sync::MutexGuard<'_, ::std::collections::HashMap<u32, ::std::string::String>> {
    state
        .lock()
        .unwrap_or_else(|_| ::std::panic!("crabrix check: the reference API's lock is poisoned"))
}

fn answer(status: u16, text: ::std::string::String) -> Answer {
    let status = ::axum::http::StatusCode::from_u16(status).expect("crabrix check: status code");
    (status, text)
}

async fn reference_show(
    ::axum::extract::State((state, _)): Extracted,
    ::axum::extract::Path(id): ::axum::extract::Path<u32>,
) -> Answer {
    match items(&state).get(&id) {
        Some(title) => answer(200, title.clone()),
        None => answer(404, ::std::format!("item {id} not found")),
    }
}

async fn reference_create(
    ::axum::extract::State((state, variant)): Extracted,
    ::axum::extract::Path(id): ::axum::extract::Path<u32>,
    body: ::std::string::String,
) -> Answer {
    let title = ::std::string::String::from(body.trim());
    if title.is_empty() && variant != Variant::BlankTitleAccepted {
        return answer(400, ::std::string::String::from("title must not be empty"));
    }
    let mut items = items(&state);
    match items.get(&id) {
        Some(existing) if *existing == title => {
            answer(200, ::std::format!("item {id} already exists"))
        }
        Some(_) => {
            if variant == Variant::ConflictOverwrites {
                items.insert(id, title);
            }
            answer(409, ::std::format!("item {id} has a different title"))
        }
        None => {
            items.insert(id, title);
            answer(201, ::std::format!("created item {id}"))
        }
    }
}

async fn reference_remove(
    ::axum::extract::State((state, variant)): Extracted,
    ::axum::extract::Path(id): ::axum::extract::Path<u32>,
) -> Answer {
    let removed = items(&state).remove(&id).is_some();
    if removed || variant == Variant::DeleteMissingIs204 {
        answer(204, ::std::string::String::new())
    } else {
        answer(404, ::std::format!("item {id} not found"))
    }
}

async fn reference_fallback(::axum::extract::State((_, variant)): Extracted) -> Answer {
    let status = if variant == Variant::FallbackIs200 {
        200
    } else {
        404
    };
    answer(status, ::std::string::String::from("no route"))
}

async fn reference_health() -> &'static str {
    "ok"
}

fn reference(variant: Variant) -> ::axum::Router {
    let state: (Items, Variant) = (::std::default::Default::default(), variant);
    ::axum::Router::new()
        .route("/health", ::axum::routing::get(reference_health))
        .route(
            "/items/{id}",
            ::axum::routing::get(reference_show)
                .post(reference_create)
                .delete(reference_remove),
        )
        .fallback(reference_fallback)
        .with_state(state)
}

async fn call(
    app: &::axum::Router,
    method: &str,
    uri: &str,
    body: &str,
) -> (u16, ::std::string::String) {
    let what = ::std::format!("{method} {uri}");
    let request = ::axum::http::Request::builder()
        .method(method)
        .uri(uri)
        .body(::axum::body::Body::from(::std::string::String::from(body)))
        .expect("crabrix check: a case's method or URI is not a valid request");
    let response = match within(&what, ::tower::ServiceExt::oneshot(app.clone(), request)).await {
        Ok(response) => response,
        Err(never) => match never {},
    };
    let status = response.status().as_u16();
    let bytes = within(&what, ::axum::body::to_bytes(response.into_body(), 1 << 20))
        .await
        .unwrap_or_else(|_| ::std::panic!("crabrix check: {what}: the body could not be read"));
    let body = ::std::string::String::from_utf8(bytes.to_vec())
        .unwrap_or_else(|_| ::std::panic!("crabrix check: {what}: the body is not UTF-8"));
    (status, body)
}

/// The check's own runner: the message for the first case that differs,
/// in the form the lesson specifies, or None when every case matches.
async fn first_mismatch(
    app: &::axum::Router,
    cases: &[Case],
) -> ::std::option::Option<::std::string::String> {
    for (index, case) in cases.iter().enumerate() {
        let (status, body) = call(app, case.method, case.uri, case.body).await;
        if status != case.status || body != case.expect {
            return Some(::std::format!(
                "case {}: {} {} expected {} {:?}, got {} {:?}",
                index + 1,
                case.method,
                case.uri,
                case.status,
                case.expect,
                status,
                body
            ));
        }
    }
    None
}

/// The learner's `check`, bounded.
async fn learner_check(
    app: &::axum::Router,
    cases: &[Case],
) -> ::std::result::Result<(), ::std::string::String> {
    within("check(app, cases)", check(app, cases)).await
}

const fn row(
    method: &'static str,
    uri: &'static str,
    body: &'static str,
    status: u16,
    expect: &'static str,
) -> Case {
    Case {
        method,
        uri,
        body,
        status,
        expect,
    }
}

pub fn run() {
    ::std::assert!(
        CASES.len() >= 8,
        "crabrix check: CASES has {} cases; write at least eight",
        CASES.len()
    );
    block(async {
        // The table itself, judged by the check's own runner.
        if let Some(failure) = first_mismatch(&reference(Variant::Real), CASES).await {
            ::std::panic!("crabrix check: the real API fails your table at {failure}");
        }
        for variant in MUTATIONS {
            let caught = first_mismatch(&reference(variant), CASES).await;
            ::std::assert!(
                caught.is_some(),
                "crabrix check: CASES does not catch the mutant {variant:?}"
            );
        }
        // The learner's runner on the learner's table agrees, naming the
        // same first case in the specified form.
        let result = learner_check(&reference(Variant::Real), CASES).await;
        ::std::assert!(
            result == Ok(()),
            "crabrix check: check(real API, CASES) returned {result:?}, expected Ok(())"
        );
        for variant in MUTATIONS {
            let expected = first_mismatch(&reference(variant), CASES).await;
            let result = learner_check(&reference(variant), CASES).await.err();
            ::std::assert!(
                result == expected,
                "crabrix check: check({variant:?}, CASES) returned {result:?}, expected Err({expected:?})"
            );
        }
        // The learner's runner on tables the check wrote.
        let in_order = [
            row("GET", "/health", "", 200, "ok"),
            row("POST", "/items/4", "x", 201, "created item 4"),
            row("GET", "/items/4", "", 200, "x"),
            row("POST", "/items/4", "x", 200, "item 4 already exists"),
        ];
        let result = learner_check(&reference(Variant::Real), &in_order).await;
        ::std::assert!(
            result == Ok(()),
            "crabrix check: check returned {result:?} for four matching cases that must run in order against one app"
        );
        let result = learner_check(&reference(Variant::Real), &[]).await;
        ::std::assert!(
            result == Ok(()),
            "crabrix check: check returned {result:?} for an empty table"
        );
        let body_only = [
            row("GET", "/health", "", 200, "ok"),
            row("GET", "/health", "", 200, "OK"),
        ];
        let result = learner_check(&reference(Variant::Real), &body_only).await;
        let wanted = "case 2: GET /health expected 200 \"OK\", got 200 \"ok\"";
        ::std::assert!(
            result == Err(::std::string::String::from(wanted)),
            "crabrix check: check returned {result:?} for a case whose body differs, expected Err({wanted:?})"
        );
        let two_wrong = [
            row("GET", "/nowhere", "", 404, "no route"),
            row("GET", "/health", "", 503, "ok"),
            row("GET", "/items/1", "", 200, "nope"),
        ];
        let result = learner_check(&reference(Variant::Real), &two_wrong).await;
        let wanted = "case 2: GET /health expected 503 \"ok\", got 200 \"ok\"";
        ::std::assert!(
            result == Err(::std::string::String::from(wanted)),
            "crabrix check: check returned {result:?} where case 2 is the first mismatch, expected Err({wanted:?})"
        );
    });
    println!("axum-table-tests: verified");
}
