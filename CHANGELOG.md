## 2026-12-03 — Labs checked by the app, unreachable fixtures, one catalog

- **QA-01:** `tokio` 1.2.0 (20 labs) and `axum` 1.2.0 (18 labs) give each Cargo lab an app-private check (`evidence.harness`). The check runs after the learner's `main` in a copy the app compiles, and prints a verdict that carries a per-attempt nonce. Both packs require `cargo-harness-v1` and app 1.2.3; catalog 30 keeps 1.1.0 next to them for older apps.
  - `verify.py` proves each of these natively and as wasm32-wasip1, against the app's exact transform:
    - the reference passes, with or without its own marker line;
    - the starter, the mutants and wrong solutions fail;
    - marker forgery, assertion removal, early exit and `macro_rules!` shadowing fail.
- **QA-02:** `algorithms` 1.0.9 adds fixtures for an unreachable target, which must give `-1`, to Dijkstra, Bellman-Ford and Jump Game II. A solution that leaves `i64::MAX` is now rejected. Five more untested requirements are listed in `editorial/qa02_dijkstra_20261203/`.
- **CAT-01:** `academy/build_paths.py` adds Tokio to `async-rust`, and Tokio, SQLite and Axum to `rust-backend`, matching the site.
- **Catalog:** catalog 30 is the public `catalog.v1.json`.

## 2026-12-01 — Tokio, SQLite and Axum 1.1.0: 30 more lessons

Each of the three courses grows by ten lessons. All lesson IDs are unchanged, so
progress carries over, and there is still no new capability or execution profile.
- `tokio` 1.1.0, 22 lessons:
  - "Why Tokio" with idle-task vs thread memory measured on an M4: 266–287 bytes
    per task; macOS refuses the 6,144th thread;
  - two new units, Shared State (Mutex across `.await`, RwLock, Notify, OnceCell)
    and Fan-out, Pools and Retries;
  - JoinSet failures and `recv_many` batching.
  - 20 labs and 36 mutants verified natively and as wasm32-wasip1.
- `sqlite` 1.1.0, 21 lessons:
  - "Why SQLite" with measured insert and lookup costs;
  - keyset pagination;
  - Queries That Answer Questions: LEFT JOIN, GROUP BY/HAVING, recursive CTEs and
    window functions;
  - Features Inside the Database: views, triggers, JSON and FTS4.
  - FTS5, VACUUM and WAL are blocked by the app's SQL authorizer, so they are
    covered as reasoning only.
  - 12 labs, 51 wrong solutions.
- `axum` 1.1.0, 21 lessons:
  - "Why Axum", comparing Axum with Express 5 and Next.js 15 on one endpoint;
  - nest/merge, raw query validation, a custom `FromRequestParts` extractor,
    body limits (413), content types (415/406);
  - a new API unit: CRUD with 201/204/404/409, pagination, request IDs, and
    table-driven tests.
  - 18 Cargo labs, 19 wrong solutions, all inside the device profile (no serde).

The non-bridge lesson count in the tests is now 863. Measurements and evidence are
in each course's editorial folder.

## 2026-11-30 — Tokio in Practice, SQLite for Your App, and Axum

Three new courses, 34 lessons (contentVersion 1.0.0, minimum app 1.1.8,
`workflow-terminal-v1`; no new capability or execution profile):
- `tokio`: 12 lessons. Eleven `compilerRun` Cargo labs on tokio 1.54.1 `rt` + `sync`
  (current-thread), ending with "Producer faster than consumer".
- `sqlite`: 11 lessons. Graded labs (`sqlite-v1`) cover typed rows, upsert,
  migrating v1 to v2 while keeping rows, and a composite index checked with
  `EXPLAIN QUERY PLAN`.
- `axum`: 11 lessons. In-memory Axum 0.8.9 routers with `State`, `Path`, errors,
  middleware and the 200/404/409 tasks lab, plus a std-v1 path-matching lab.

Every Cargo lab was run with `cargo run`, `cargo test` and as a wasm32-wasip1 build:
the reference passes, and the starter and wrong variants fail. The SQL labs were run
against a desktop stand-in for the device SQL host, with the same authorizer and
limits. The non-bridge lesson count in the tests is now 833.
[editorial/tokio_sqlite_axum_20261130](editorial/tokio_sqlite_axum_20261130/).

## 2026-11-23 — "Rust at a glance" and "What Rust Is"

Both bridge courses (1.0.1) now open with a theory unit on how Rust differs in
general: compiled ahead of time to a native executable, no garbage collector or
built-in runtime, what safe Rust rules out and what it does not, and how to read
rustc diagnostics. Rust Basics 1.0.10 starts with a new lesson, "What Rust Is";
Foundations lessons move down one place, with IDs, questions and answers unchanged.
All new code was checked with rustc 1.89.0 and 1.100.0, clang and sanitizers,
Node.js 22 and `tsc --strict`.

## 2026-11-23 — Rust for C Developers and Rust for Node.js Developers

Two new courses, 17 lessons each, put one habit from C or from JavaScript/TypeScript
next to its Rust equivalent: a `bridge` object holds the other language's code, 2–4
"what changes" rows and `credits`, the Academy lessons whose rule the lesson teaches
and checks (30 per course). Finishing a bridge lesson marks those lessons as known in
the app; it gives no XP or achievements. 26 of the 34 lessons are compiled port
challenges. Every Rust example, practice program, stub, reference solution and wrong
port was checked with rustc 1.89.0 and 1.100.0; C with clang and sanitizers (8
findings the prose relies on); JavaScript on Node.js 22; TypeScript with `tsc --strict`.
Packs require the `bridge-lessons-v1` capability, so older apps do not list them.
Each lesson has a deterministic side-by-side diagram (`tools/bridge_illustrations.py`).
Contract, verification and credit reports: [editorial/bridges_20261123](editorial/bridges_20261123/SPEC.md).

## 2026-11-13 — recall questions for flashcards

Every lesson now has authored recall questions in `writing.recall`: two per Rust
lesson and one per Algorithms step, 996 in all, replacing the app's generic
"What is the core idea of …?" card from Crabrix 1.1.9. Claims about program
output, compile errors and Tokio behaviour were checked with rustc 1.99 and Tokio
1.54.1, and SQL claims with SQLite. Algorithms 1.0.8, Basics 1.0.9, Concurrency
1.0.10, Interview 1.1.2, Ownership 1.0.11, Projects 1.1.1 and Systems 1.0.10 keep
lesson IDs, answers and answer positions; older apps ignore the new field.
Signed catalog sequence 25 builds on 24.

## 2026-11-06 — precision and senior coverage review

Twelve existing readings correct test-profile, dispatch, Copy/Clone, drop order,
closure/thread, associated-type, channel, cancellation and FFI contracts. Six
code-generated diagrams follow the corrected text. Ownership 1.0.9, Projects
1.0.11, Concurrency 1.0.9 and Systems 1.0.9 preserve lesson IDs, checks and answer
positions. Seven executable semantic checks and 28 package/editorial tests pass.
The [senior coverage review](editorial/senior_20261106/README.md) records remaining
advanced depth gaps rather than treating introductory coverage as complete.
Complete website Academy reading is now public without registration; content
redistribution rights and citation requirements are unchanged.

# Changelog

## Audit corrections — 1 November 2026

Catalog sequence 17 updates Basics, Algorithms, Ownership, Projects and Systems to
1.0.7, Concurrency to 1.0.6 and Interview to 1.1.1. Examples 1.0.4 is unchanged.
All 754 lessons were reviewed against real rustc and Cargo runs. False claims,
truncated rules, generic misconceptions, traces and transfers, stale images and
inline markup are corrected. Atlas adds 117 adversarial cases (94 known wrong
solutions now fail), 14 corrected programs and explicit task contracts.
Lesson IDs, order and answer indices are unchanged.
[Record](editorial/academy_20261101/README.md).

## Interview 1.1.0 — 29 October 2026

- Review all 40 existing questions and retain their progress identities.
- Add 12 focused Rust topics, code-to-rule maps and oral follow-ups.
- Correct borrow/Arc/move/HTTP/quorum/idempotency/performance claims.
- Validate 754 lessons and 48 executable/expected-diagnostic Rust checks.

## 20 October 2026 — Interview 1.0.6 follow-up

Correct buffering and dynamic-dispatch rules, questions and complete worked
examples. Replace the one-syscall-per-buffer infographic with an accurate
ImageGen diagram. Catalog sequence 13 changes only Interview, retaining the
Basics 1.0.6 and Systems 1.0.5 assets from sequence 12.

## Catalog sequence 5 — 2026-10-03

- Published Examples CoursePack 1.0.2 with a code-specific How it works section in every one of the 46 project guides. Each README now has at least 140 words.
- Corrected descriptions that implied features absent from the unchanged Rust sources, including category totals, tree lookup, turn taking, and draw detection.
- Retained the four local diagrams, project IDs, Rust and Cargo files, and the seven lesson CoursePacks unchanged.

## Catalog sequence 4 — 2026-10-03

- Published immutable Examples CoursePack 1.0.1 with expanded project-specific README guides for all 46 examples.
- Added original local diagrams and captions for Ferris Pixel Art, Run-Length Encoder, Maze Pathfinder, and Mandelbrot Canvas. Rust sources and Cargo manifests did not change.
- Kept the seven lesson CoursePacks unchanged; the signed catalog points to their same content digests and the new Examples package.

## Catalog sequence 3 — 2026-10-03

- Split the 46 Academy Examples into an optional `examples` CoursePack 1.0.0.
- Added a descriptive `README.md` to the 20 examples that lacked one; all 46 now have one.
- Published Cargo & Real Projects 1.0.2 without a duplicate gallery. Its lessons and
  starter projects are unchanged. Earlier packages remain immutable.
- Added a second publisher key with an overlap period; both public keys remain trusted.

## 1.0.1 — 2026-09-30

- Completed the baseline export with 99 base Term Train pairs omitted from
  1.0.0. Total term pairs: 358. Course and lesson identities are unchanged.
- Published catalog sequence 2. Version 1.0.0 remains immutable.

## 1.0.0 — 2026-09-30

- Exported the complete seven-course legacy Academy and Algorithm Atlas.
- Added deterministic CoursePack v1 packaging, signed descriptors/catalog,
  structural verification, and semantic parity tooling.
- Retained the 46 authored gallery projects and 259 exported expansion/Atlas
  term pairs; the base deck was completed in 1.0.1.
