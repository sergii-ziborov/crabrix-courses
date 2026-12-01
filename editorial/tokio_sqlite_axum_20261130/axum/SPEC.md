# Axum: Routers, State and Extractors (course `axum` 1.1.0)

Authoring candidate for revision `tokio_sqlite_axum_20261130`. Version 1.1.0 (1 December
2026) extends the 11 lessons of 1.0.0 to 21 in six units: a first reading lesson, Why Axum,
and nine new Cargo labs; every 1.0.0 lesson ID, check and project is unchanged. Course order 12,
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
crates and that all 18 locks pin the same graph. The nine 1.1.0 labs use only APIs
inside this profile: `Router::nest`/`merge`, `RawQuery`, `FromRequestParts` and
`OptionalFromRequestParts`, `DefaultBodyLimit`, `HeaderMap`, `Extension`,
`middleware::from_fn_with_state` and `to_bytes`; queries and JSON are handled by hand.

`json` + `query` were also checked: they build for wasm32-wasip1 on desktop but add
seven more crates (serde, serde_json, serde_urlencoded, serde_path_to_error,
form_urlencoded, ryu, zmij) that were never
qualified on a phone, so they appear only in desktop-labelled prose.

## Lessons

| # | id | unit | kind | check |
|---|----|------|------|-------|
| 1 | axum-why-axum (new) | axum-start (new) | planned, reading | reasoning |
| 2 | axum-router-oneshot | axum-routing | runnable, Cargo lab | compilerRun |
| 3 | axum-methods-fallback | axum-routing | runnable, Cargo lab | compilerRun |
| 4 | axum-route-matching | axum-routing | runnable, std-v1 lab | algorithmChallenge |
| 5 | axum-nest-merge (new) | axum-routing | runnable, Cargo lab | compilerRun |
| 6 | axum-path-extractor | axum-extractors | runnable, Cargo lab | compilerRun |
| 7 | axum-shared-state | axum-extractors | runnable, Cargo lab | compilerRun |
| 8 | axum-raw-query (new) | axum-extractors | runnable, Cargo lab | compilerRun |
| 9 | axum-custom-extractor (new) | axum-extractors | runnable, Cargo lab | compilerRun |
| 10 | axum-body-limit (new) | axum-extractors | runnable, Cargo lab | compilerRun |
| 11 | axum-into-response | axum-responses | runnable, Cargo lab | compilerRun |
| 12 | axum-error-type | axum-responses | runnable, Cargo lab | compilerRun |
| 13 | axum-content-types (new) | axum-responses | runnable, Cargo lab | compilerRun |
| 14 | axum-task-service (core lab) | axum-service | runnable, Cargo lab | compilerRun |
| 15 | axum-oneshot-tests | axum-service | runnable, Cargo lab | compilerRun |
| 16 | axum-middleware | axum-service | runnable, Cargo lab | compilerRun |
| 17 | axum-desktop-server | axum-service | planned (desktop only) | reasoning |
| 18 | axum-crud-store (new) | axum-api (new) | runnable, Cargo lab | compilerRun |
| 19 | axum-pagination (new) | axum-api | runnable, Cargo lab | compilerRun |
| 20 | axum-request-id (new) | axum-api | runnable, Cargo lab | compilerRun |
| 21 | axum-table-tests (new) | axum-api | runnable, Cargo lab | compilerRun |

Units: axum-start (level 11, new, first), axum-routing, axum-extractors, axum-responses,
axum-service, axum-api (level 15, new, last). New lessons were appended to existing units;
no existing lesson moved. Only two lessons are `planned`: Why Axum and the desktop server.

What each new lab grades, and the wrong variant it was checked against:

| lab | contract | wrong variant (must fail) |
|-----|----------|---------------------------|
| nest-merge | `nest` under /api/v1 and /users/{user}, `merge`, scoped fallbacks, 405 | prefix repeated inside the nested router |
| raw-query | `RawQuery` split, `+`/`%XX` decoding, 400 for unknown, repeated, undecodable and out-of-range parameters | repeated key: last value wins |
| custom-extractor | `FromRequestParts<AppState>` bearer key: 401 + `www-authenticate`, 400, 403 in handler; `OptionalFromRequestParts` | `Option<Caller>` swallows a bad key (0.7 semantics) |
| body-limit | router-wide, tighter and looser per-route `DefaultBodyLimit`, inclusive boundaries, raw `Request` bounded with `to_bytes` | raw upload read with `usize::MAX` |
| content-types | 415 by media type (parameters, case), accept negotiation, 406, `vary: accept`, JSON and RFC 4180 CSV escaping | whole-value `content-type` comparison |
| crud-store | server ids, 201 + `location`, PUT 200/404/409, DELETE 204/404, 405, refused writes change nothing | id = count + 1 (overwrites after a delete) |
| pagination | limit 1..=50, u32 offset, clamped slice, `x-total-count`, RFC 8288 next link, link walk sees 23 tasks once | next link when start + limit <= total |
| request-id | `from_fn_with_state`, extensions, `x-request-id` reuse/issue, access log incl. 400 and 404 | layers swapped: log runs outside and writes id=- |
| table-tests | case table + runner naming the first mismatch; real API passes, four mutants fail | runner compares statuses only |

The core lab (14) builds a Router with `State<Arc<Mutex<HashMap<u32, String>>>>`,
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

Why Axum is a `planned` lesson with `reasoning` evidence (correct answer 1). Its
illustration is a measurement chart instead of a code map, rendered by illustrate.py
from `evidence/why-axum-20261201/summary.json`; its alt text carries every value.
Its example runs in the device profile (in memory); its practice code is the exact
desktop server that was measured.

std-v1 lab: separate private harness, required `pub fn resolve`, forbidden TODO,
exact `PASS axum-route-matching` output, as in workflow_route_20261107.

## Why Axum benchmark evidence

`evidence/why-axum-20261201/` holds verbatim copies of the raw results
(`results-rust.json`, `results-express.json`, `results-next.json`), the harness
(`bench.py`, `cold.py`) and the three measured projects without node_modules or
target (`rust-axum/` with its Cargo.lock, `node-express/`, `next15/`). `summary.json`
maps every number in the lesson to its source field. Recorded 1 December 2026 on an
Apple M4 with macOS 27.2: GET /api/hello, ApacheBench `-n 20000 -c 50`, no keep-alive,
warm second run; axum 0.8.9 on tokio 1.54.1 (multi-thread), Express 5.3.0 on Node.js
22.13.1, Next.js 15.5.29 with `next start`.

Two figures are owner-reported rather than present in the raw files: the median cold
starts (6.6, 166 and 794 ms; cold.py's per-run output was not kept, and the single
`cold_start_ms` in the results files is a first launch) and the deploy sizes. The sizes
were cross-checked on the bench folder: release binary 1,668,800 bytes (1.6 MiB;
stripped 1.2 MiB), Express node_modules 3,848 KiB (3.8 MiB), Next.js node_modules
without its dev dependencies 330,432 KiB (about 323 MiB) plus 36 MiB of `.next`, so
the lesson states the `.next` build separately. The lesson states the caveat: Next.js
is a full-stack React framework and the test uses none of its rendering, so the numbers
show runtime cost, not a verdict.

## Reproduce

```sh
python3 editorial/tokio_sqlite_axum_20261130/axum/author.py
python3 editorial/tokio_sqlite_axum_20261130/axum/illustrate.py
python3 tools/recompute_digests.py axum
python3 editorial/tokio_sqlite_axum_20261130/axum/verify.py
python3 tools/coursepack.py validate --courses courses/ --schema schemas/
python3 -m unittest discover -s tests
python3 tools/coursepack.py build --courses courses/ --out /tmp/axum-build --deterministic
```

`tools/complete_lesson_illustrations.py` also covers the course (it renders a map
for any lesson without one), but it ends with a hard-coded lesson-count check. 1.0.0
moved three test assertions from 799 to 810 academy lessons; with the other
courses of this revision they stood at 833, and 1.1.0 adds ten lessons, so
`tests/test_recall_questions.py`, `tests/test_editorial_quality.py` and
`tests/test_coursepack.py` now see 843 until the coordinator updates them.
illustrate.py uses the same renderer and skips the leading `use` block so the
code panel shows the handler code; re-running it leaves the 1.0.0 maps byte-identical.

verify.py runs, per Cargo lab and with the course's own Cargo.toml/Cargo.lock
(`--locked --offline`): reference `cargo run` + `cargo test` natively and for
wasm32-wasip1 under Node's WASI preview1; the unchanged starter (run, test, wasm),
the wrong variant and a forged variant (wrong code printing the success line
first) must not satisfy the compilerRun rule; the worked example runs natively
and on wasm. Every unchanged 1.1.0 starter compiles, fails `cargo run` (exit 101,
no success line) and fails `cargo test`; every reference passes its unit tests
(two for nest-merge, three for the other eight) natively and under WASI. The std-v1 lab passes reference and rejects unchanged, wrong and
forged variants, and a real Axum Router agrees with all twelve harness cases.
The desktop example is built with default Axum features and Tokio macros,
rt-multi-thread, net and signal, answers 200 ok and 404 over TCP and exits 0 on
SIGINT.

For Why Axum, verify.py checks that the lesson quotes the warm-run values of the raw
results files, runs the in-memory example natively and under WASI, and rebuilds the
practice code (asserted identical to the measured `main.rs`) with the benchmark's own
Cargo.lock, `--release --locked --offline`, then expects 200 `application/json`
{"message":"hello"} from 127.0.0.1:3001. It does not re-run the load test.
Two probes back statements in the new prose: `probes/device-claims.rs` (device
profile, run natively because wasm32-wasip1 aborts on panic and the probe uses
`catch_unwind`) checks that `Body` is not limited by `DefaultBodyLimit`, that the
limit counts bytes read rather than `content-length`, the nested trailing-slash and
`method_not_allowed_fallback` behaviour, and the three router panics quoted;
`probes/desktop-extractors/` (desktop, own lock) checks the default `Query` and `Json`
rejections quoted in the raw-query and content-types lessons (duplicate field 400,
unknown key ignored, 415, 400, 422).

Not covered here: the Crabrix on-device compiler, WasmKit and a phone. Run the
app's local Cargo lesson gate on the signed test pack before publication.
