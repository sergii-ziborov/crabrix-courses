# Axum: Routers, State and Extractors (course `axum` 1.0.0)

Authoring candidate for revision `tokio_sqlite_axum_20261130`. Course order 12,
theme `projects`, minimum app 1.1.8 with `workflow-terminal-v1` (the labs use the
project terminal). It continues the std-only `route-http` unit of Cargo & Real
Projects with the Axum framework API itself.

## Device profile

Every Cargo lab uses exactly the qualified on-device profile from the app's
2026-10-25 Axum measurement (iPhone 13 mini: 22 uncached crates, about 126 s,
thermal state nominal to serious, in-memory request only, no TCP):

```toml
axum = { version = "=0.8.9", default-features = false }
tower = { version = "=0.5.2", default-features = false, features = ["util"] }
tokio = { version = "=1.54.1", default-features = false, features = ["rt"] }
```

Edition 2021, current-thread runtime built with `Builder::new_current_thread()`
and `block_on`; requests go through `tower::ServiceExt::oneshot`. No serde derive,
no `json`/`query` features, no `#[tokio::main]`/`#[tokio::test]`. Each Cargo.lock
is a desktop Cargo lock pinned to the qualified versions (`cargo update --precise`);
the app accepts desktop locks as a superset of the device graph. verify.py checks
that the resolved wasm32-wasip1 normal-dependency set equals the qualified 22
crates and that all nine locks pin the same graph.

`json` + `query` were also checked: they build for wasm32-wasip1 on desktop but add
seven more crates (serde, serde_json, serde_urlencoded, serde_path_to_error,
form_urlencoded, ryu, zmij) that were never
qualified on a phone, so they appear only in desktop-labelled prose.

## Lessons

| # | id | unit | kind | check |
|---|----|------|------|-------|
| 1 | axum-router-oneshot | axum-routing | runnable, Cargo lab | compilerRun |
| 2 | axum-methods-fallback | axum-routing | runnable, Cargo lab | compilerRun |
| 3 | axum-route-matching | axum-routing | runnable, std-v1 lab | algorithmChallenge |
| 4 | axum-path-extractor | axum-extractors | runnable, Cargo lab | compilerRun |
| 5 | axum-shared-state | axum-extractors | runnable, Cargo lab | compilerRun |
| 6 | axum-into-response | axum-responses | runnable, Cargo lab | compilerRun |
| 7 | axum-error-type | axum-responses | runnable, Cargo lab | compilerRun |
| 8 | axum-task-service (core lab) | axum-service | runnable, Cargo lab | compilerRun |
| 9 | axum-oneshot-tests | axum-service | runnable, Cargo lab | compilerRun |
| 10 | axum-middleware | axum-service | runnable, Cargo lab | compilerRun |
| 11 | axum-desktop-server | axum-service | planned (desktop only) | reasoning |

The core lab (8) builds a Router with `State<Arc<Mutex<HashMap<u32, String>>>>`,
extracts `Path<u32>` and a `String` body, and verifies 404, 201, 200, 200 (identical
retry), 409, 400 and 405 with in-memory requests, then asserts that rejected
requests stored nothing.

## Grading

Cargo labs: `compilerRun` with `expectedOutput: contains "<id>: all checks passed"`,
`requiresSourceChange: true` and `requiredFiles: [Cargo.toml, Cargo.lock, src/main.rs]`.
The app enforces exactly that (RustLearningPath.swift): changed tree, successful
run, stdout contains the line. It has no source-fragment rules for compilerRun, so
a learner who deletes the assertions and prints the line would pass; the line is
printed only after all assertions in `main` and is backed by `#[cfg(test)]` tests.

std-v1 lab: separate private harness, required `pub fn resolve`, forbidden TODO,
exact `PASS axum-route-matching` output, as in workflow_route_20261107.

## Reproduce

```sh
python3 editorial/tokio_sqlite_axum_20261130/axum/author.py
python3 editorial/tokio_sqlite_axum_20261130/axum/illustrate.py
(cd tools && python3 recompute_digests.py axum --courses ../courses)
python3 editorial/tokio_sqlite_axum_20261130/axum/verify.py
python3 tools/coursepack.py validate --courses courses/ --schema schemas/
python3 -m unittest discover -s tests
python3 tools/coursepack.py build --courses courses/ --out /tmp/axum-dist --deterministic
```

`tools/complete_lesson_illustrations.py` also covers the course (it renders a map
for any lesson without one), but it ends with a hard-coded 799-lesson check; the
course adds 11, so that check and three test assertions now see 810.
illustrate.py uses the same renderer and skips the leading `use` block so the
code panel shows the handler code.

verify.py runs, per Cargo lab and with the course's own Cargo.toml/Cargo.lock
(`--locked --offline`): reference `cargo run` + `cargo test` natively and for
wasm32-wasip1 under Node's WASI preview1; the unchanged starter (run, test, wasm),
the wrong variant and a forged variant (wrong code printing the success line
first) must not satisfy the compilerRun rule; the worked example runs natively
and on wasm. The std-v1 lab passes reference and rejects unchanged, wrong and
forged variants, and a real Axum Router agrees with all twelve harness cases.
The desktop example is built with default Axum features and Tokio macros,
rt-multi-thread, net and signal, answers 200 ok and 404 over TCP and exits 0 on
SIGINT.

Not covered here: the Crabrix on-device compiler, WasmKit and a phone. Run the
app's local Cargo lesson gate on the signed test pack before publication.
