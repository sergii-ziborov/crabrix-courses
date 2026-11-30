"""Authored text of the Axum course. author.py turns it into the course tree.

Every Cargo lesson repeats the same device-profile paragraph so a learner who
opens any lab sees what runs on the phone and what is desktop-only.
"""

LOCAL_PROFILE = (
    "Local Cargo profile: the project pins Axum 0.8.9 with `default-features = false`, "
    "Tower 0.5.2 with only `util` (for `ServiceExt::oneshot`) and Tokio 1.54.1 with only "
    "`rt`, and it ships its Cargo.lock. Prepare the pinned packages once on each device; "
    "after that Run, Debug and the terminal work without a network. The first build "
    "compiles 22 crates on the phone and takes about two minutes (measured on an iPhone 13 "
    "mini), and the phone gets warm while it runs; later builds normally reuse the compiled "
    "dependencies. The router runs in memory: every request goes through `oneshot`, and no "
    "socket is opened. Desktop only, not part of this profile: `axum::serve`, "
    "`tokio::net::TcpListener`, `#[tokio::main]` and `#[tokio::test]` (Tokio's macros, net "
    "and multi-thread features), Axum's `json` and `query` features (`Json`, `Query`), and "
    "serde derive macros such as `#[derive(Deserialize)]`."
)


def terminal(filter_word: str) -> str:
    return (
        "Terminal practice: `cargo run` prints one line per check and the success line; "
        f"`cargo test` runs the unit tests in src/main.rs, and `cargo test {filter_word}` runs "
        "only the tests whose names contain that word. Run `cargo fmt --check` before you "
        "finish, `cargo check` for a quick compile without running, and `cargo tree` to see "
        "the pinned crates. Do not use `cargo serve` with this project: it is the std-only "
        "HTTP adapter of the route lessons and refuses projects with dependencies."
    )


GRADING = (
    "How the lab is graded: the app accepts the lab when you changed the starter, the "
    "project built and exited successfully, and stdout contains the success line. The "
    "line is printed only after every assertion in `main` has passed, so it is the "
    "assertions, not the line, that carry the proof. Deleting them and printing the line "
    "by hand would fool the counter but not you."
)

DOCS = {"title": "axum 0.8.9 documentation", "url": "https://docs.rs/axum/0.8.9/axum/"}

LESSONS = [
    {
        "id": "axum-router-oneshot",
        "unit": "axum-routing",
        "kind": "cargo",
        "title": "A Router You Can Call Without a Socket",
        "concept": "Handlers become services; oneshot sends one request in memory",
        "minutes": 25,
        "summary": "Build an Axum `Router` from async handler functions and call it with in-memory requests, with no network involved.",
        "rule": "A Router is a tower Service from Request to Response, so you can call it directly without a socket.",
        "explanation": [
            "Axum is a thin layer over three crates. `http` supplies `Request`, `Response`, `StatusCode` and headers. `tower` supplies the `Service` trait: an asynchronous function from a request to a response, plus a readiness check. Tokio is the runtime that polls the futures. A handler is an ordinary `async fn` whose arguments are extractors and whose return type implements `IntoResponse`. `get(health)` wraps the function in a `MethodRouter`, and `Router::new().route(\"/health\", get(health))` attaches it to a path. Nothing listens yet: a Router is a value that describes how to answer requests.",
            "Because `Router` implements tower's `Service<Request>`, you can call it like any other service. `tower::ServiceExt::oneshot` waits until the service is ready, calls it with one request and resolves to the response. `Request::builder().uri(\"/health\").body(Body::empty())` builds the request, and `axum::body::to_bytes(body, limit)` collects the response body with an explicit size limit. `oneshot` takes the service by value, so the lab clones the Router for each request. The clone is cheap: the route table is shared behind an `Arc`.",
            "A handler that returns `&'static str` or `String` produces 200 OK with `content-type: text/plain; charset=utf-8`. Captures in Axum 0.8 are written `/{name}`. The Axum 0.7 form `/:name` now panics when the route is registered, with a message telling you to use `{capture}`; that mistake is the wrong variant this lab was checked against.",
            "There is no `#[tokio::main]` here. That attribute is a macro from Tokio's macros feature, which this profile does not enable. `Builder::new_current_thread().build()` creates the same single-threaded runtime explicitly, and `block_on` drives the future to completion. The lab wraps that in a small `run` helper that the unit tests reuse.",
            LOCAL_PROFILE,
            terminal("hello"),
            GRADING,
        ],
        "exampleCaption": "A one-route Router answers an in-memory GET /ping with 200 and the body pong; no port is opened.",
        "task": "Open the lab project. Implement `health` (body `ok`) and `hello` (body `Hello, NAME!`), then register GET /health and GET /hello/{name} in `app()`. Run it: `main` sends four in-memory requests and prints the success line only when every status and body matches. Then run `cargo test`.",
        "success": "Four check lines print, followed by `axum-router-oneshot: all checks passed`, and `cargo test` reports two passing tests.",
        "question": "What does `app.clone().oneshot(request)` do in this lab?",
        "answers": [
            "It starts a TCP listener on a random port and sends the request through it",
            "It calls the Router once as a tower Service and returns the Response, without any socket",
            "It compiles the route table into a static file that the app serves",
        ],
        "correctAnswer": 1,
        "feedback": "A Router is a Service. `oneshot` waits for readiness, calls it once with the request and yields the response; no listener or port exists.",
        "recall": [
            {
                "question": "Axum 0.8 is given `.route(\"/hello/:name\", get(hello))`. What happens, and what is the correct pattern?",
                "answer": "Registering the route panics: Axum 0.8 rejects segments that start with `:` and tells you to use `{capture}`. Write `/hello/{name}`; the handler still extracts the value with `Path<String>`.",
            },
            {
                "question": "Why does the lab call `app.clone().oneshot(..)` for each request instead of `app.oneshot(..)`?",
                "answer": "`oneshot` takes the service by value and consumes it. Cloning keeps the original Router for the next request, and the clone is cheap because the route table is shared behind an `Arc`.",
                "code": "let first = app.clone().oneshot(get(\"/health\")).await?;\nlet second = app.clone().oneshot(get(\"/hello/Ann\")).await?;",
            },
        ],
        "misconception": "An Axum application can only be exercised by starting a server and sending real HTTP over a socket.",
        "correction": "Router implements tower's Service; `oneshot` calls it with an in-memory Request, which is how this phone profile and most Axum tests work.",
        "traceSteps": [
            ("Build", "`Router::new().route(\"/health\", get(health))` stores a MethodRouter for the path; nothing listens yet."),
            ("Call", "`oneshot(request)` polls readiness, calls the Router, matches /health, runs the handler and converts its return value with `IntoResponse`."),
            ("Read", "`to_bytes(body, limit)` collects the body, and the check compares status and text with the contract."),
        ],
        "transferChallenge": "Add GET /version that returns `env!(\"CARGO_PKG_VERSION\")`, add a check in `main` and a unit test, and predict the status of GET /version/ with a trailing slash before you run it.",
        "resources": [DOCS, {"title": "tower ServiceExt::oneshot", "url": "https://docs.rs/tower/0.5.2/tower/trait.ServiceExt.html#method.oneshot"}],
    },
    {
        "id": "axum-methods-fallback",
        "unit": "axum-routing",
        "kind": "cargo",
        "title": "Methods, 405 and the Fallback 404",
        "concept": "Chain methods on one path; send unmatched paths to an explicit fallback",
        "minutes": 25,
        "summary": "Combine several methods on one path, observe Axum's automatic 405 with an `allow` header, and replace the default 404 with your own fallback.",
        "rule": "A known path with an unsupported method is 405 Method Not Allowed; an unknown path goes to the fallback, which must set 404 itself.",
        "explanation": [
            "`route` takes a path and a `MethodRouter`. `get(list_tasks).post(create_task)` builds one MethodRouter that answers GET and POST on the same path. Calling `route` again for the same path with a different method merges into the same MethodRouter, but registering the same method twice panics with an overlapping-route error, so chaining is the clearer habit. A GET route also answers HEAD: the handler runs and the body is dropped.",
            "When the path matches but the method does not, the MethodRouter answers 405 Method Not Allowed and lists what it accepts in the `allow` header, for example `GET,HEAD,POST`. You get this for free, and the lab checks it. The std-only lab Route Method and Path Together in Cargo & Real Projects states the same rule by hand: resolve the resource first, then the method.",
            "When no path matches, the Router calls its fallback. Without one it answers an empty 404. `.fallback(not_found)` installs any handler, and that handler can take extractors: `Method` and `Uri` give the method and target of the unmatched request. Watch the return type. A handler that returns only a `String` answers 200 OK, whatever its name says. A fallback meant as not found must return the status itself, for example `(StatusCode::NOT_FOUND, message)`; the 200 version is this lab's wrong variant. Use `uri.path()` rather than the whole URI so a query string does not leak into the message.",
            "Matching is exact and case-sensitive: /Tasks and /tasks/ are different paths from /tasks and fall through to the fallback. The query string is not part of the path, so /tasks?limit=5 still matches /tasks.",
            LOCAL_PROFILE,
            terminal("fallback"),
            GRADING,
        ],
        "exampleCaption": "GET and POST share /items; PATCH gets 405 with an allow header, and an unknown path reaches the fallback 404.",
        "task": "Chain POST /tasks (201, body `created`) onto the existing GET route, implement `not_found` to answer 404 with `no route for METHOD /path`, and install it with `.fallback`. Run until `axum-methods-fallback: all checks passed` appears, then run `cargo test`.",
        "success": "DELETE /tasks and POST /health answer 405 with the right `allow` lists, unknown paths answer your 404 text, and both unit tests pass.",
        "question": "The router has `.route(\"/tasks\", get(list).post(create))` and a fallback. What does DELETE /tasks get?",
        "answers": [
            "404 from the fallback, because no DELETE route exists",
            "200 with an empty body",
            "405 with `allow: GET,HEAD,POST`",
        ],
        "correctAnswer": 2,
        "feedback": "The path matched, so the MethodRouter answers 405 and lists the allowed methods. The fallback runs only when no path matches.",
        "recall": [
            {
                "question": "Why does a fallback written as `async fn not_found() -> String` break a 404 contract?",
                "answer": "`String` implements `IntoResponse` as 200 OK with a text body. The fallback only decides which handler runs; the status comes from what it returns, so return `(StatusCode::NOT_FOUND, text)`.",
            },
            {
                "question": "What happens with `.route(\"/a\", get(x)).route(\"/a\", post(y))`, and with `.route(\"/a\", get(x)).route(\"/a\", get(z))`?",
                "answer": "The first merges into one MethodRouter that serves GET and POST. The second panics while the router is built, because GET is registered twice for the same path.",
            },
        ],
        "misconception": "Any request that the router cannot serve should be a 404.",
        "correction": "404 means the path is unknown; 405 means the path exists without that method, and Axum adds the `allow` header for you.",
        "traceSteps": [
            ("Match the path", "The Router looks up /tasks; an unknown path such as /missing goes straight to the fallback."),
            ("Match the method", "The MethodRouter for /tasks has GET, HEAD and POST; DELETE gets 405 with that list in `allow`."),
            ("Fallback status", "The fallback's return value decides the status, so it returns `StatusCode::NOT_FOUND` explicitly."),
        ],
        "transferChallenge": "Add an OPTIONS handler for /tasks that returns 204 and an `allow` header you write yourself, then compare it with the automatic header on a 405 response.",
        "resources": [DOCS, {"title": "Router::fallback", "url": "https://docs.rs/axum/0.8.9/axum/struct.Router.html#method.fallback"}],
    },
    {
        "id": "axum-route-matching",
        "unit": "axum-routing",
        "kind": "std",
        "title": "How Captures and Wildcards Match a Path",
        "concept": "Static segments beat captures, captures beat wildcards, then the method decides",
        "minutes": 30,
        "summary": "Model the router's matching rules in plain Rust: captures, wildcards, static priority, HEAD and the 404 or 405 split.",
        "rule": "Pick the most specific pattern that matches the path, then check the method: no pattern is 404, a pattern without the method is 405.",
        "explanation": [
            "Axum hands path matching to the matchit crate. A pattern is split into segments at `/`. A literal segment must be equal to the request segment, byte for byte and case-sensitive. `{name}` captures exactly one non-empty segment, so /tasks/ does not match /tasks/{id}. `{*name}` is a wildcard: it must be the last segment and captures the rest of the path, slashes included, but at least one character. The query string is not part of the path.",
            "Several patterns can match one path. Registering /tasks/{id} and /tasks/new is allowed, and /tasks/new goes to the static route whatever the registration order: at the first segment where patterns differ, a literal beats a capture and a capture beats a wildcard. Two patterns that differ only in a capture name, such as /a/{id} and /a/{name}, are a conflict, and the router panics while it is built.",
            "Method resolution happens after path matching. Once a pattern wins, only its methods count, even if a less specific pattern has the requested method: POST /tasks/new is 405 when the static route has only GET. HEAD is served by a GET route.",
            "Captures are matched raw. The `Path` extractor percent-decodes them afterwards, so /users/ann%20lee/tasks/3 reaches the handler as ann lee, while a capture that decodes to invalid UTF-8, such as %FF, is rejected with 400 before the handler runs. Your function returns raw captures, like the router does.",
            "This lab is std-only and graded on the phone, with no Axum dependency and no two-minute build. Its twelve cases were cross-checked on desktop against a real Axum 0.8.9 Router built from the same route table, and Axum agreed with every expected status and capture list.",
            "The compiler lab is independent of the reading question. Edit solution.rs; the app supplies a separate caller with normal, boundary and adversarial inputs. A successful unchanged demonstration does not prove your implementation.",
        ],
        "exampleCaption": "One pattern matched against one path: literal segments compare, captures collect name and value, and counts must agree.",
        "task": "Implement `resolve(routes, method, path)` in solution.rs. Routes are (method, pattern) pairs. Drop the query string. Literal segments must be equal, `{name}` captures one non-empty segment, and a final `{*name}` captures the non-empty rest, slashes included. Prefer the most specific match: at the first differing segment a literal beats a capture, which beats a wildcard. Return (200, captures in order) when the winning pattern has the method (HEAD counts as GET), (405, empty) when it does not, and (404, empty) when nothing matches.",
        "success": "The separate caller accepts your `resolve` and rejects the unchanged TODO, a first-match implementation and a printed success message.",
        "question": "Routes GET /tasks/{id} and GET /tasks/new are both registered. Which one handles GET /tasks/new?",
        "answers": [
            "Whichever was registered first",
            "/tasks/new, because a static segment beats a capture",
            "Neither: Axum answers 409 because the request is ambiguous",
        ],
        "correctAnswer": 1,
        "feedback": "Matching prefers the most specific segment: literal over capture over wildcard, independent of registration order.",
        "recall": [
            {
                "question": "With /files/{*path} registered, what do GET /files/docs/a.txt and GET /files/ return in Axum 0.8?",
                "answer": "The first matches with path = docs/a.txt: a wildcard captures the rest of the path, slashes included. /files/ is 404 because a wildcard must capture at least one character.",
            },
            {
                "question": "Why does /users/ann%20lee/tasks/3 reach the handler as ann lee, while /names/%FF is rejected?",
                "answer": "Routing matches the raw path; the `Path` extractor percent-decodes each capture afterwards. %20 decodes to a space. %FF is not valid UTF-8, so `Path<String>` rejects the request with 400 before the handler runs.",
            },
        ],
        "misconception": "Routes are tried in registration order and the first match wins.",
        "correction": "Axum's router chooses the most specific match: literal segments beat captures, which beat wildcards, whatever the order of `route` calls.",
        "traceSteps": [
            ("Normalise", "Split off the query string and compare the path segment by segment; trailing slashes and case are significant."),
            ("Choose", "Among matching patterns, rank segments literal, capture, wildcard and keep the most specific pattern."),
            ("Method", "Return 200 with captures if the winner has the method or HEAD maps to GET, 405 if it does not, and 404 if nothing matched."),
        ],
        "transferChallenge": "Add a case to your own copy of the harness where /tasks/{id}/notes and /tasks/{*rest} both exist, predict which one wins for /tasks/7/notes and for /tasks/7/files/a, and explain the ranking for each.",
        "resources": [DOCS, {"title": "matchit 0.8 routing rules", "url": "https://docs.rs/matchit/0.8.4/matchit/"}],
    },
    {
        "id": "axum-path-extractor",
        "unit": "axum-extractors",
        "kind": "cargo",
        "title": "Typed Path, Body and Query Extractors",
        "concept": "Extractors parse the request before the handler body runs",
        "minutes": 30,
        "summary": "Extract typed path captures, a `String` body and the raw query, and see a failed extraction answer 400 before your code runs.",
        "rule": "Handler arguments are extractors: request-part extractors such as Path come first, the single body extractor comes last, and a failed extraction answers for you.",
        "explanation": [
            "Every handler argument is an extractor. Arguments that read only the request head implement `FromRequestParts`: `Path`, `RawQuery`, `Method`, `Uri`, `HeaderMap` and `State`. An argument that consumes the body implements `FromRequest`: `String`, `Bytes` or the whole `Request`. A request has one body, so at most one body extractor is allowed, and it must be the last argument. Put `String` before `Path` and the function no longer implements `Handler`; the compiler error mentions `Handler<_, _>` not being satisfied, which is confusing until you know this rule.",
            "`Path<T>` deserializes the captures into `T` through serde. Single values and tuples need no derive: `Path<u32>` parses one capture, and `Path<(String, u32)>` takes the captures in the order they appear in the route. If parsing fails, Axum answers 400 Bad Request with a message such as Cannot parse seven to a u32, and your handler never runs. That is a feature: the handler body can assume a valid number. Unit 3 shows how to replace that default message with your own error type.",
            "A `String` body extractor reads the whole body as UTF-8 and rejects invalid UTF-8 with 400. Axum applies a default body limit of 2 MB to these extractors; a larger body is answered with 413 Payload Too Large.",
            "On desktop you would often write `Query<Params>` and `Json<T>` with a struct that derives `Deserialize`. Both need Axum features (`query` and `json`) that this profile leaves off, and serde derive macros are not qualified on the phone. The lab therefore uses `RawQuery`, which yields the unparsed query as `Option<String>`, and a plain `String` body. These choices are a profile limit, not a recommendation against `Json` on a server.",
            LOCAL_PROFILE,
            terminal("path"),
            GRADING,
        ],
        "exampleCaption": "A tuple Path and a String body: page 12 parses, while the word twelve is rejected with 400 before the handler runs.",
        "task": "Give each handler its extractors: `Path<u32>` for /tasks/{id}, `Path<(String, u32)>` for /users/{user}/tasks/{id}, `Path<u32>` plus a `String` body (last) for POST /tasks/{id}/notes answering 201, and `RawQuery` for /search, answering `no query` when it is absent. Run until `axum-path-extractor: all checks passed` appears; the run also shows the 400 messages for non-numeric ids.",
        "success": "All six contract checks and the three 400 rejections pass, including the percent-decoded user name, and the three unit tests pass.",
        "question": "Why must `body: String` be the last handler argument?",
        "answers": [
            "It consumes the request body, which only one extractor can do, and Axum requires that extractor last",
            "Rust evaluates function arguments from right to left",
            "A `String` is larger in memory than a `Path`",
        ],
        "correctAnswer": 0,
        "feedback": "Request-part extractors can run in any number; the body can be taken once, so the body extractor must come last.",
        "recall": [
            {
                "question": "GET /tasks/seven reaches a route whose handler takes `Path<u32>`. What status comes back, and does your handler run?",
                "answer": "400 Bad Request, with a message saying the value cannot be parsed to a u32. The handler never runs: the `Path` extractor rejected the request first.",
            },
            {
                "question": "Which extractors from this lesson need extra Axum features, and what does the on-device profile use instead?",
                "answer": "`Query<T>` needs the `query` feature and `Json<T>` needs `json`; neither is enabled with `default-features = false`. The phone profile reads `RawQuery` (an `Option<String>`) and a plain `String` body instead.",
            },
        ],
        "misconception": "A handler should receive raw strings and validate every capture itself.",
        "correction": "Typed extractors such as `Path<u32>` validate before the handler runs and answer 400 on failure, so the handler body works with checked values.",
        "traceSteps": [
            ("Parts", "Request-part extractors such as `Path` and `RawQuery` read the head; they may appear in any number."),
            ("Body", "The last argument may consume the body, here as `String`, within the default 2 MB limit."),
            ("Reject or run", "If any extractor fails, its rejection becomes the response; otherwise the handler runs with typed values."),
        ],
        "transferChallenge": "Change /tasks/{id} to take `Path<u8>` and predict the status for /tasks/255 and /tasks/256 before running. Then write which status a client should expect for a body of invalid UTF-8.",
        "resources": [DOCS, {"title": "axum::extract", "url": "https://docs.rs/axum/0.8.9/axum/extract/index.html"}],
    },
    {
        "id": "axum-shared-state",
        "unit": "axum-extractors",
        "kind": "cargo",
        "title": "Shared State with State and Arc",
        "concept": "with_state, Clone, Arc and a short-lived Mutex",
        "minutes": 25,
        "summary": "Give every handler the same data with `with_state`, and see why state is Clone and mutable parts live behind `Arc<Mutex<..>>`.",
        "rule": "Axum clones the state for every request, so data that must be shared and changed lives behind an Arc and changes go through a lock.",
        "explanation": [
            "`Router<S>` carries the type of the state its handlers need. While routes extract `State<AppState>`, the router is a `Router<AppState>`: it is still missing that state and cannot serve requests. `.with_state(state)` supplies it and returns a `Router<()>`, the type that implements `Service` and accepts `oneshot`. Forget `with_state` and the program does not compile.",
            "For every request, the `State` extractor clones the state, so the state type must implement `Clone`. `#[derive(Clone)]` is a built-in derive, not a procedural macro crate, and it works in this profile. Cloning must be cheap and must share data. A plain `u64` field would be copied into each request, and every increment would be lost when the request ends. `Arc<Mutex<u64>>` clones only the pointer, so every request, every clone of the Router and the code that built the state see one counter. Read-only configuration needs no lock: an `Arc<str>` greeting is shared and immutable.",
            "`std::sync::Mutex` is the right lock when you lock, change and unlock without an `.await` in between, as every handler in the lab does. Holding a std guard across an `.await` would block other requests on a multi-threaded server, and its guard is not `Send`. If you need to hold a lock across an await, Tokio's `sync` feature provides an async mutex; usually it is better to restructure. On this current-thread runtime nothing runs in parallel, but the same code stays correct on a multi-threaded desktop server.",
            "Larger applications split state into parts with `FromRef`, so a handler can extract only the part it needs. The derive for it lives behind Axum's `macros` feature; a hand-written `impl FromRef` works anywhere.",
            LOCAL_PROFILE,
            terminal("state"),
            GRADING,
        ],
        "exampleCaption": "Three POSTs share one Arc-backed counter, and the caller's own clone of the state sees the final count of 3.",
        "task": "Implement `record_visit` (lock, add one, return the new count), `count_visits` (return the count unchanged) and `greet` (return the stored greeting). Run until `axum-shared-state: all checks passed`: the checks include a cloned router that shares the count and a second router with its own fresh state.",
        "success": "Counts go 0, 1, 2, 3, 4 across the router and its clone, the separate router stays at 0, and both unit tests pass.",
        "question": "State is `#[derive(Clone)] struct AppState { visits: u64 }`, and a handler does `state.visits += 1`. What do later requests see?",
        "answers": [
            "The incremented value, because State is shared by reference",
            "The original value: each request gets its own clone, so the change is lost",
            "A compile error, because State can never be mutable",
        ],
        "correctAnswer": 1,
        "feedback": "`State` hands each request a clone. Only data behind a shared pointer such as `Arc<Mutex<u64>>` survives the request.",
        "recall": [
            {
                "question": "What does `.with_state(state)` change about a Router's type, and why must it come before `oneshot`?",
                "answer": "It turns `Router<AppState>`, a router still missing its state, into `Router<()>`, which implements `Service` and can be called. Without it the handlers that extract `State<AppState>` have no state, and the code does not compile.",
            },
            {
                "question": "When is `std::sync::Mutex` the right lock inside an Axum handler, and when would you need an async mutex?",
                "answer": "Use the std Mutex when you lock, change and unlock without an `.await` in between, as this lab does. Holding a lock across an `.await` needs an async-aware lock such as Tokio's mutex (its `sync` feature), or a design that avoids it.",
            },
        ],
        "misconception": "Router state is a single shared object passed by reference to every handler.",
        "correction": "The state is cloned per request; sharing comes from `Arc` inside it, and mutation goes through a lock such as `Mutex`.",
        "traceSteps": [
            ("Attach", "`with_state(state)` turns `Router<AppState>` into a servable `Router<()>`."),
            ("Clone", "Each request's `State` extractor clones `AppState`; the `Arc` fields point at the same counter."),
            ("Lock briefly", "The handler locks, increments and drops the guard before returning, with no `.await` in between."),
        ],
        "transferChallenge": "Add a `last_visitor: Arc<Mutex<Option<String>>>` field filled from a POST body, and write a test that proves a cloned router sees the value while a router built from fresh state does not.",
        "resources": [DOCS, {"title": "Sharing state with handlers", "url": "https://docs.rs/axum/0.8.9/axum/index.html#sharing-state-with-handlers"}],
    },
    {
        "id": "axum-into-response",
        "unit": "axum-responses",
        "kind": "cargo",
        "title": "Status, Headers and Bodies with IntoResponse",
        "concept": "Tuples, StatusCode and your own types become responses",
        "minutes": 30,
        "summary": "Return status codes, headers and bodies as tuples, and implement `IntoResponse` for your own type so a handler can return it directly.",
        "rule": "A handler returns anything that implements IntoResponse; in a tuple the status comes first, header parts in the middle and the body last.",
        "explanation": [
            "Axum converts a handler's return value with `IntoResponse`. Text types become 200 OK with `content-type: text/plain; charset=utf-8`. A `StatusCode` alone is a response with an empty body, which is right for 204 No Content. Tuples combine parts: `(StatusCode::CREATED, body)` sets the status; `(StatusCode::CREATED, [(header::LOCATION, \"/tasks/3\")], body)` also adds headers. In a tuple the status must come first and the body last, and anything in between must be a header part. Axum adds `content-length` for a complete body.",
            "When the same shape appears in several handlers, give it a type. The lab's `TaskView` implements `IntoResponse` once: it writes the JSON body, sets `content-type: application/json`, adds an `x-task-id` header and returns `Response`. Handlers then simply return `TaskView`, and the HTTP details live in one place.",
            "The phone profile has no serde_json, so the lab builds JSON by hand with a small escaping function. Quotes and backslashes in a title must be escaped, or a title such as say \"hi\" would break the document; the std-only lab Encode a Valid JSON Boundary in Cargo & Real Projects goes deeper into escaping. On desktop you would enable Axum's `json` feature and return `Json(value)`, which serializes with serde and sets the content type for you.",
            "`impl IntoResponse` as a return type must still be one concrete type. If one branch returns a string and another a tuple, call `.into_response()` in each branch and return `Response`. A complete `Response` can also be built with `Response::builder()` when you need full control.",
            LOCAL_PROFILE,
            terminal("json"),
            GRADING,
        ],
        "exampleCaption": "A tuple response with a status, two headers and a CSV body; Axum adds content-length itself.",
        "task": "Implement `IntoResponse for TaskView` (200, `content-type: application/json`, `x-task-id`, body built with `json_string`), make `create` answer 201 with `location: /tasks/3` and body `created`, and make `purge` answer 204. Run until `axum-into-response: all checks passed` appears; the title with quotes must stay valid JSON.",
        "success": "Status, content type, `x-task-id`, `location` and bodies all match, the escaped title is valid JSON, and the three unit tests pass.",
        "question": "A handler returns `(StatusCode::CREATED, [(header::LOCATION, \"/tasks/3\")], \"created\")`. What does the client receive?",
        "answers": [
            "201 Created, a location header of /tasks/3 and the body created",
            "200 OK with a JSON array body",
            "Nothing: a tuple is not a valid return type for a handler",
        ],
        "correctAnswer": 0,
        "feedback": "Tuples implement `IntoResponse`: the status first, header pairs in the middle and the body last.",
        "recall": [
            {
                "question": "Why does this fail to compile, and how do you fix it?",
                "answer": "`impl IntoResponse` must be one concrete type, but the branches return `&str` and a tuple. Call `.into_response()` in both branches and return `Response`, or make both branches the same tuple shape.",
                "code": "fn pick(ok: bool) -> impl IntoResponse {\n    if ok { \"yes\" } else { (StatusCode::NOT_FOUND, \"no\") }\n}",
            },
            {
                "question": "What content type does a handler that returns `String` produce, and why does `TaskView` set its own?",
                "answer": "`String` becomes `text/plain; charset=utf-8`. The lab's body is JSON, so `TaskView` adds `content-type: application/json` itself; on desktop the `Json` wrapper from the `json` feature would set it for you.",
            },
        ],
        "misconception": "A handler must build a full Response by hand to set a status or a header.",
        "correction": "Status codes, header arrays and bodies compose as tuples, and your own types implement `IntoResponse` once.",
        "traceSteps": [
            ("Return", "The handler returns a tuple, a `StatusCode` or a type such as `TaskView`."),
            ("Convert", "`IntoResponse` applies the status, inserts each header and sets the body; `content-length` is added."),
            ("Verify", "The check reads the status, one named header and the body text from the in-memory response."),
        ],
        "transferChallenge": "Add a `TaskList` type whose `IntoResponse` writes a JSON array of `TaskView` objects and sets an `x-total-count` header, and test it with an empty list and with a title that contains a backslash.",
        "resources": [DOCS, {"title": "axum::response", "url": "https://docs.rs/axum/0.8.9/axum/response/index.html"}],
    },
    {
        "id": "axum-error-type",
        "unit": "axum-responses",
        "kind": "cargo",
        "title": "Errors That Become Responses",
        "concept": "One error enum, one IntoResponse impl, and the ? operator in handlers",
        "minutes": 30,
        "summary": "Return `Result<T, ApiError>` from handlers, convert lower-level errors with `From` and `?`, and decide each error's status in a single `IntoResponse` impl.",
        "rule": "Handlers return Result, and the error type's IntoResponse impl is the one place that maps failures to statuses and safe messages.",
        "explanation": [
            "`Result<T, E>` implements `IntoResponse` when both `T` and `E` do. That makes the ordinary Rust error style work in handlers: return `Result<String, ApiError>`, use `?` on fallible steps and let the error convert itself into a response. The lab's `ApiError` has three variants, and its `IntoResponse` impl maps them to 400, 404 and 410 with fixed messages. Every handler that returns `ApiError` gets the same statuses, and changing a status is a one-line edit.",
            "`?` converts errors through `From`. Parsing the raw capture with `raw.parse::<u32>()` fails with `ParseIntError`; `impl From<ParseIntError> for ApiError` lets `?` turn it into `ApiError::BadId` with the parse message. Here the handler takes `Path<String>` and parses it itself, so a bad id gets your message, bad task id: invalid digit found in string, instead of Axum's default rejection text. Another way is to take `Result<Path<u32>, PathRejection>` and map the rejection.",
            "Choose statuses by what the client can do next. 400 means the request itself is malformed. 404 means the resource does not exist. 409 means it conflicts with the current state. 410 Gone says the resource existed and was removed on purpose. For unexpected internal failures, answer a generic 500 and keep details such as file paths or lock errors in logs: they help attackers and confuse clients.",
            "Crates such as thiserror derive `Display` and `From` for error enums. They are procedural macros and belong to the desktop profile; here `From` is written by hand. A panic is not an error response: on a desktop server a panicking handler drops the connection unless a catch-panic layer is installed, so never `unwrap` an expected failure.",
            LOCAL_PROFILE,
            terminal("variant"),
            GRADING,
        ],
        "exampleCaption": "An AuthError enum answers 401 without a token, 403 for a guest and lets the admin through.",
        "task": "Implement `IntoResponse for ApiError` (BadId 400 with `bad task id: REASON`, NotFound 404 with `task ID not found`, Archived 410 with `task ID was archived`), `find` (missing is NotFound, archived is Archived) and `show` (parse with `?`, reject 0, then `find(id)?`). Run until `axum-error-type: all checks passed`.",
        "success": "The six requests return 200, 200, 404, 410, 400 and 400 with the exact messages, and both unit tests pass.",
        "question": "Where should the decision that NotFound means 404 live in this design?",
        "answers": [
            "In every handler, just before each return",
            "Once, in the `IntoResponse` impl of `ApiError`",
            "In the router's fallback handler",
        ],
        "correctAnswer": 1,
        "feedback": "The error type owns the mapping. Handlers say what went wrong; `IntoResponse` decides how that looks over HTTP.",
        "recall": [
            {
                "question": "What makes `let id: u32 = raw.parse()?;` compile inside a handler that returns `Result<String, ApiError>`?",
                "answer": "`parse::<u32>()` fails with `ParseIntError`, and `?` converts it through `From<ParseIntError> for ApiError`, which the lab implements. Without that impl the line does not compile.",
            },
            {
                "question": "Why map an unexpected internal failure to a generic 500 body instead of returning the error's text?",
                "answer": "Internal details such as file paths, SQL or lock errors help attackers and confuse clients. Log the detail and answer a stable, safe message; expected failures such as 404 or 409 get precise, documented bodies.",
            },
        ],
        "misconception": "Each handler should build its own error responses with ad hoc statuses.",
        "correction": "One error enum with one `IntoResponse` impl keeps statuses consistent, and `?` with `From` keeps handlers short.",
        "traceSteps": [
            ("Fail", "`raw.parse()?` or `find(id)?` returns early with an `ApiError`."),
            ("Convert", "`Result<String, ApiError>` uses the error's `IntoResponse`, which picks status and message."),
            ("Answer", "The client sees 400, 404 or 410 with the fixed text; the handler never formats a status itself."),
        ],
        "transferChallenge": "Add `ApiError::Internal(String)` that logs its detail with `eprintln!` but answers 500 with the body internal error, and write a test proving the detail never appears in the response body.",
        "resources": [DOCS, {"title": "Error handling in axum", "url": "https://docs.rs/axum/0.8.9/axum/error_handling/index.html"}],
    },
    {
        "id": "axum-task-service",
        "unit": "axum-service",
        "kind": "cargo",
        "title": "Lab: Tasks with State, Path, 200, 404 and 409",
        "concept": "Combine State, Path and a body into one consistent task contract",
        "minutes": 40,
        "summary": "Build the task service: GET answers 200 or 404, POST creates with 201, replays an identical create with 200 and refuses a different title with 409.",
        "rule": "Check and change under one lock: a create inserts, recognizes an identical retry, or refuses a conflict without changing stored data.",
        "explanation": [
            "This lab joins the previous lessons into one service. The state is `Arc<Mutex<HashMap<u32, String>>>`, attached with `with_state`. One route, /tasks/{id}, chains GET and POST. GET extracts `State` and `Path<u32>` and answers 200 with the stored title or 404 with task ID not found. POST extracts `State`, `Path<u32>` and the title as a `String` body, which comes last.",
            "The create contract follows the retry lesson in Cargo & Real Projects. A client that times out cannot know whether its POST arrived, so it sends the same request again. An identical retry must not fail: if the stored title equals the new one, answer 200 task ID already exists and change nothing. A different title for an existing id is a real conflict: answer 409 Conflict and keep the original. A blank title is invalid input, 400. Only a new id inserts and answers 201. The checks also cover 400 for a non-numeric id, from the `Path` rejection, and 405 for DELETE, from the MethodRouter. At the end `main` asserts that exactly one task is stored, which proves the rejected requests changed nothing.",
            "Take the decision and make the insert while holding one `MutexGuard`. If you looked the id up under one lock and inserted under another, a second request could insert the same id in between, and both clients would believe they had created it. A single guard makes check and insert one step. Nothing interleaves inside a handler on this current-thread runtime, but the same code stays correct on a multi-threaded desktop server. Trim the title before comparing so a trailing newline from a client does not turn a retry into a conflict.",
            LOCAL_PROFILE,
            terminal("conflict"),
            GRADING,
        ],
        "exampleCaption": "Shared HashMap state behind a Path capture: a known item answers 200 and an unknown one 404.",
        "task": "Implement `show_task` (200 with the title or 404 `task ID not found`) and `create_task` (trim the title; 400 `title must not be empty`; 200 `task ID already exists` for an identical retry; 409 `task ID has a different title`; otherwise insert and 201 `created task ID`). Keep the decision and the insert under one lock. Run until `axum-task-service: all checks passed`, then run `cargo test conflict`.",
        "success": "The eight-step script, the 400 and 405 checks and the final one-task assertion pass, and `cargo test` reports three passing tests.",
        "question": "Task 1 is stored with the title write tests. POST /tasks/1 arrives with the body ship it. What should happen?",
        "answers": [
            "Overwrite the title and answer 201",
            "Answer 404, because that title is unknown",
            "Answer 409 Conflict and keep write tests",
        ],
        "correctAnswer": 2,
        "feedback": "A different title for an existing id is a conflict. Refuse it with 409 and leave the stored task unchanged; only an identical retry gets 200.",
        "recall": [
            {
                "question": "Why does the lab check and insert while holding one `MutexGuard`, instead of checking under one lock and inserting under another?",
                "answer": "Between two separate locks another request could insert the same id, so both creates would believe they had won. One guard makes check and insert a single step, which stays correct on a multi-threaded desktop server too.",
            },
            {
                "question": "Which responses in the task contract must leave the stored map unchanged?",
                "answer": "All except the first successful create: 404 reads, the 200 identical retry, the 409 conflict, and 400 for a blank title or a non-numeric id. The lab's final assertion checks that exactly one task was stored.",
            },
        ],
        "misconception": "A repeated POST with the same id should always fail, and a different body should simply overwrite.",
        "correction": "An identical retry is answered as success without a second effect, and a different body is a 409 conflict that leaves the original intact.",
        "traceSteps": [
            ("Extract", "`State`, `Path<u32>` and the `String` body arrive in that order; a bad id is a 400 before the handler runs."),
            ("Decide under one lock", "Missing id inserts with 201, the same title answers 200, and a different title answers 409."),
            ("Prove no side effects", "Later GETs still return the first title, and the map holds exactly one task."),
        ],
        "transferChallenge": "Add DELETE /tasks/{id} answering 204 when a task existed and 404 otherwise, then decide and test what an identical DELETE retry should return in your contract.",
        "resources": [DOCS, {"title": "RFC 9110: 409 Conflict", "url": "https://www.rfc-editor.org/rfc/rfc9110.html#name-409-conflict"}],
    },
    {
        "id": "axum-oneshot-tests",
        "unit": "axum-service",
        "kind": "cargo",
        "title": "Test Handlers In Memory with cargo test",
        "concept": "Request::builder, oneshot, to_bytes and a hand-built runtime in tests",
        "minutes": 30,
        "summary": "Write the request helper that both `main` and the unit tests use, and run real libtest tests against the Router with `cargo test`.",
        "rule": "Test the HTTP contract through the Router: build a Request, send it with oneshot and assert the status and body.",
        "explanation": [
            "Testing through the Router checks what a client sees: routing, method matching, extraction, rejections and `IntoResponse`. Calling a handler function directly skips all of that. A wrong path pattern, a missing `with_state`, a 400 rejection or a 405 never shows up in such a test. The helper in this lab is the same `send` used throughout the course, and here you write it yourself. Build a request with `Request::builder()`, the method, the URI and `Body::from(text)`. Send it with `app.clone().oneshot(request).await`. Read `status()`, then collect the body with `to_bytes(body, 64 * 1024)`; the limit protects the test from an unbounded body.",
            "`#[tokio::test]` is a macro from Tokio's macros feature, which this profile does not enable. The lab's `run` helper builds a current-thread runtime and calls `block_on`, so a plain `#[test]` function can drive async code. Each test builds its own `app(Notes::default())`. libtest may run tests in any order, and on desktop in parallel threads, so tests must not share state. When you need many requests through one service without cloning, `ServiceExt::ready` followed by `call` is the alternative to `oneshot`.",
            "On the phone, `cargo test` runs real libtest for the selected entry, here src/main.rs. Integration tests in a tests/ directory, dev-dependencies and doctests are outside the terminal profile, so the tests live in a `#[cfg(test)] mod tests` next to the code. `cargo test read` runs only tests whose names contain read, which is handy while you fix one case.",
            LOCAL_PROFILE,
            terminal("read"),
            GRADING,
        ],
        "exampleCaption": "One helper sends GET /version through oneshot; main and a plain #[test] both use it with a hand-built runtime.",
        "task": "Implement `send(app, method, uri, body)`: build the request with method, URI and `Body::from(body)`, send it through `app.clone().oneshot`, and return the status and the body text collected with `to_bytes(.., 64 * 1024)`. Run until `axum-oneshot-tests: all checks passed`, then run `cargo test` and `cargo test read`.",
        "success": "The seven-step script passes and `cargo test` reports four passing tests, including the one that proves each test starts from empty state.",
        "question": "Why does the lab's test module use a `run` helper instead of `#[tokio::test]`?",
        "answers": [
            "`#[tokio::test]` comes from Tokio's macros feature, which the phone profile does not enable",
            "libtest cannot run any code that uses futures",
            "`#[tokio::test]` only works in integration tests",
        ],
        "correctAnswer": 0,
        "feedback": "The attribute is a procedural macro behind Tokio's macros feature. A hand-built current-thread runtime does the same work in a plain `#[test]`.",
        "recall": [
            {
                "question": "What does a test that calls `read(State(notes), Path(7)).await` directly miss, compared with sending GET /notes/7 through the Router?",
                "answer": "It skips routing, method matching, extraction and rejections: a wrong path pattern, a missing `with_state`, a 400 for /notes/abc or a 405 are never exercised. Calling through `oneshot` tests the contract a client sees.",
            },
            {
                "question": "Why does every test in the lab build its own `app(Notes::default())`?",
                "answer": "libtest may run tests in any order, and on desktop in parallel threads. Fresh state per test keeps one test's notes from changing another test's expected counts.",
            },
        ],
        "misconception": "Handler functions are best unit-tested by calling them directly with hand-made extractors.",
        "correction": "Send requests through the Router with `oneshot`, so routing, extraction and response conversion are part of every test.",
        "traceSteps": [
            ("Build", "`Request::builder().method(m).uri(u).body(Body::from(text))` describes exactly one request."),
            ("Send", "`app.clone().oneshot(request).await` runs the full Router stack in memory."),
            ("Assert", "Compare the status and the `to_bytes` body text, with fresh state in every test."),
        ],
        "transferChallenge": "Extend `send` to accept a slice of header pairs, then write a test that sends `content-type: text/plain` and one that sends a 3 MB body and expects 413.",
        "resources": [DOCS, {"title": "tower ServiceExt (oneshot, ready, call)", "url": "https://docs.rs/tower/0.5.2/tower/trait.ServiceExt.html"}],
    },
    {
        "id": "axum-middleware",
        "unit": "axum-service",
        "kind": "cargo",
        "title": "Middleware with from_fn, layer and route_layer",
        "concept": "Wrap handlers to add headers or reject requests early",
        "minutes": 30,
        "summary": "Write middleware as async functions, stamp every response with `layer`, and guard only the matched admin routes with `route_layer`.",
        "rule": "Middleware runs around the inner service: it may answer early or change the response; layer wraps everything including the fallback, route_layer only matched routes.",
        "explanation": [
            "`axum::middleware::from_fn` turns an `async fn(Request, Next) -> Response` into a tower layer. Inside, `next.run(request).await` calls the rest of the stack, so code before that line sees the request and code after it sees the response. Returning a response without calling `next` answers early: the lab's `require_token` returns 401 when the `authorization` header is not the expected bearer token.",
            "`Router::layer` wraps every route added before it and the fallback too, which is why even the 404 carries the `x-served-by` header in this lab. Layers nest: in `.layer(a).layer(b)` the last one, `b`, is outermost, so requests pass b, then a, then the handler, and responses come back through a, then b. `Router::route_layer` applies only when a route matched. The lab puts the token check on the admin sub-router with `route_layer` and merges it into the main router, so /admin/stats needs the token while /admin/other still answers 404 and does not reveal that an auth check exists. Using `.layer` for the guard instead would turn the public page and every unknown path into 401, which is this lab's wrong variant.",
            "Tower's `util` feature, enabled here for `oneshot`, is all the middleware support this profile carries. The common ready-made layers for CORS, tracing, compression and timeouts live in tower-http, and timeouts also need Tokio's time feature; both belong to the desktop profile. `from_fn_with_state` gives middleware access to router state. The token in this lab is a teaching constant; a real service stores secrets outside the source and compares them in constant time.",
            LOCAL_PROFILE,
            terminal("layer"),
            GRADING,
        ],
        "exampleCaption": "A from_fn layer reads content-length and answers 413 before the handler sees a body over 16 bytes.",
        "task": "Implement `stamp` (run the rest of the stack, then insert `x-served-by: crabrix-lab`) and `require_token` (allow only `authorization: Bearer lab-token`, otherwise answer 401 `missing or wrong token` without calling `next`). The wiring is given. Run until `axum-middleware: all checks passed`.",
        "success": "Public and admin requests answer 200, 401 and 404 exactly as listed, every response carries `x-served-by`, and both unit tests pass.",
        "question": "The token check is applied with `.layer` on the whole app instead of `.route_layer` on the admin router. What changes?",
        "answers": [
            "Nothing; both apply only to matched routes",
            "The public page and unknown paths now answer 401 too",
            "Only the order of the response headers changes",
        ],
        "correctAnswer": 1,
        "feedback": "`layer` wraps every route and the fallback, so the guard now runs for everything. `route_layer` limits it to matched routes of that router.",
        "recall": [
            {
                "question": "In `Router::new().route(..).layer(a).layer(b)`, which middleware sees the request first?",
                "answer": "`b`. Each `layer` wraps everything added before it, so the last layer is outermost: requests pass b, then a, then the handler, and responses return through a, then b.",
            },
            {
                "question": "Why does GET /admin/other answer 404, not 401, in the lab?",
                "answer": "The token check is a `route_layer`, which runs only after a route matched. /admin/other matches nothing, so the fallback answers 404, and the outer `stamp` layer still adds `x-served-by`.",
            },
        ],
        "misconception": "Middleware order does not matter, and an auth layer should wrap the whole application.",
        "correction": "The last `layer` is outermost, and guards belong on the routes they protect, applied with `route_layer` so unknown paths stay 404.",
        "traceSteps": [
            ("Outer layer", "`stamp` wraps everything, calls `next.run` and adds `x-served-by` to whatever comes back."),
            ("Route layer", "For matched admin routes, `require_token` answers 401 early or calls the handler."),
            ("Fallback", "Unmatched paths skip the route layer and reach the 404 fallback, still stamped."),
        ],
        "transferChallenge": "Use `from_fn_with_state` to count rejected admin requests in shared state, expose the count at GET /admin/rejections behind the same guard, and test it.",
        "resources": [DOCS, {"title": "axum::middleware", "url": "https://docs.rs/axum/0.8.9/axum/middleware/index.html"}],
    },
    {
        "id": "axum-desktop-server",
        "unit": "axum-service",
        "kind": "planned",
        "title": "From In-Memory Router to a Desktop Server",
        "concept": "axum::serve, TcpListener and graceful shutdown, on desktop only",
        "minutes": 20,
        "summary": "Serve the same Router over TCP on a desktop with `TcpListener` and `axum::serve`, and know exactly what differs from the phone profile.",
        "rule": "Keep Router construction in one function; only the desktop entry point binds a socket and serves it.",
        "explanation": [
            "Desktop only. Everything in this lesson runs on a Mac, Linux or Windows machine with Cargo, not in the Crabrix app. The phone profile has no qualified TCP listener, and the app's `cargo serve` adapter is std-only and refuses projects with dependencies.",
            "The server needs features the phone labs left off. In Cargo.toml use `axum = \"=0.8.9\"` with its default features, which include the `tokio` and `http1` features behind `axum::serve`, and `tokio = { version = \"=1.54.1\", features = [\"macros\", \"rt-multi-thread\", \"net\", \"signal\"] }`. `#[tokio::main]` comes from macros and starts the multi-threaded runtime, net provides `TcpListener` and signal provides `ctrl_c`.",
            "The entry point binds a listener and hands it to `axum::serve` together with the Router. `app()` is the same kind of function as in the phone labs, so every `oneshot` test you wrote still tests the server's behaviour. `with_graceful_shutdown` stops accepting new connections when Ctrl-C arrives and lets in-flight requests finish before `serve` returns. Bind 127.0.0.1 while you develop; inside a container you bind 0.0.0.0 so the port can be published.",
            "Desktop practice: run `cargo run` in one terminal, then `curl -i http://127.0.0.1:3000/health` in another; expect 200 with the body ok, and 404 for any other path. Press Ctrl-C and the server exits cleanly. This example was built and exercised that way while this course was authored.",
            "On desktop you can also turn on what the phone profile left out: `Json` and `Query` with serde derive, tower-http layers for tracing, CORS, compression and timeouts, and an async database. The Task Ledger route in Cargo & Real Projects ships a complete desktop companion of this kind, with Axum 0.8.9, SQLx and SQLite, a Dockerfile, CI and an acceptance probe. Port the task service from this course into it as your next step, and keep its in-memory tests.",
        ],
        "exampleCaption": "Desktop only: the Router served over TCP on 127.0.0.1:3000 with graceful shutdown on Ctrl-C.",
        "practiceCode": "// DESKTOP ONLY: read the port from the environment, keep app() unchanged.\nuse axum::{routing::get, Router};\n\nfn app() -> Router {\n    Router::new().route(\"/health\", get(|| async { \"ok\" }))\n}\n\n#[tokio::main]\nasync fn main() {\n    let port: u16 = std::env::var(\"PORT\")\n        .ok()\n        .and_then(|value| value.parse().ok())\n        .unwrap_or(3000);\n    let listener = tokio::net::TcpListener::bind((\"127.0.0.1\", port))\n        .await\n        .unwrap();\n    axum::serve(listener, app()).await.unwrap();\n}\n",
        "task": "On a desktop, create a Cargo project with the dependency lines from the explanation, paste the example, run it and query /health and an unknown path with `curl -i`. Then move the task service's `app()` from the lab into it, keep its tests, and stop the server with Ctrl-C.",
        "success": "You can name which lines are desktop-only, the server answers curl, and the in-memory tests still pass against the same `app()`.",
        "question": "Which part of the desktop server can stay identical to the phone labs?",
        "answers": [
            "The `#[tokio::main]` entry point",
            "The `app()` function that builds the Router",
            "The `TcpListener` binding",
        ],
        "correctAnswer": 1,
        "feedback": "Only the entry point changes. The Router built by `app()` is the same value whether `oneshot` or `axum::serve` drives it.",
        "recall": [
            {
                "question": "Which features does the desktop example add beyond the phone profile, and what does each one enable?",
                "answer": "Axum's default features, including `tokio` and `http1` for `axum::serve`; Tokio's `macros` for `#[tokio::main]`, `rt-multi-thread` for its default runtime, `net` for `TcpListener` and `signal` for `ctrl_c`.",
            },
            {
                "question": "What does `with_graceful_shutdown` change when you press Ctrl-C?",
                "answer": "The server stops accepting new connections and lets in-flight requests finish before `serve` returns, instead of the process ending in the middle of a response.",
            },
        ],
        "misconception": "Moving to a real server means rewriting the routes and their tests.",
        "correction": "The Router is the same value; only the entry point changes from `oneshot` to a `TcpListener` and `axum::serve`.",
        "traceSteps": [
            ("Bind", "`TcpListener::bind(\"127.0.0.1:3000\")` claims the port; this needs Tokio's net feature."),
            ("Serve", "`axum::serve(listener, app())` accepts connections and drives the same Router."),
            ("Stop", "`with_graceful_shutdown` waits for `ctrl_c`, then finishes in-flight requests and returns."),
        ],
        "transferChallenge": "Serve the task service from the lab on desktop, create a task with `curl -i -X POST --data-binary 'write tests' http://127.0.0.1:3000/tasks/1`, repeat it and send a different title, and match the statuses with your in-memory tests.",
        "resources": [DOCS, {"title": "axum::serve", "url": "https://docs.rs/axum/0.8.9/axum/fn.serve.html"}, {"title": "Task Ledger companion source (ZIP)", "url": "https://crabrix.com/examples/task-ledger-route.zip"}],
    },
]

UNITS = [
    {"id": "axum-routing", "level": 11, "title": "Routers and Handlers",
     "subtitle": "Services, methods, fallbacks and path matching"},
    {"id": "axum-extractors", "level": 12, "title": "Extractors and State",
     "subtitle": "Typed paths, bodies, raw queries and shared state"},
    {"id": "axum-responses", "level": 13, "title": "Responses and Errors",
     "subtitle": "IntoResponse tuples, custom types and error enums"},
    {"id": "axum-service", "level": 14, "title": "Service Lab, Tests and Serving",
     "subtitle": "The task contract, cargo test, middleware and desktop serving"},
]

TERMS = [
    ("axum-router", "axum-router-oneshot", "Router", "Maps paths and methods to handlers and implements tower's Service."),
    ("axum-oneshot", "axum-router-oneshot", "ServiceExt::oneshot", "Calls a service once with one request, entirely in memory."),
    ("axum-fallback", "axum-methods-fallback", "fallback", "Handler for requests whose path matches no route; it sets its own status."),
    ("axum-capture", "axum-route-matching", "{id} capture", "Axum 0.8 path segment that captures one value; {*rest} captures the remainder."),
    ("axum-extractor", "axum-path-extractor", "Extractor", "Handler argument that parses part of the request or rejects it."),
    ("axum-state", "axum-shared-state", "State<S>", "Extractor that hands each request a clone of the router's state."),
    ("axum-into-response", "axum-into-response", "IntoResponse", "Trait that turns a handler's return value into an HTTP response."),
    ("axum-error", "axum-error-type", "Result<T, ApiError>", "Handler return type whose error converts itself into a status and message."),
    ("axum-middleware", "axum-middleware", "middleware::from_fn", "Turns an async function of Request and Next into a layer."),
    ("axum-serve", "axum-desktop-server", "axum::serve", "Desktop-only: serves a Router on a TcpListener."),
]
