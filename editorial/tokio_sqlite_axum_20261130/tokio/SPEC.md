# Tokio in Practice — course specification (30 November 2026, revised 3 December 2026)

Course ID `tokio`, content version 1.2.0, editorial revision
`tokio_sqlite_axum_20261130`. Twenty-two lessons in six units, theme
`concurrency`, order 10. The pack requires Crabrix 1.2.3,
`workflow-terminal-v1` (lessons send the learner to the in-app terminal for
`cargo test`, `cargo tree`, `cargo fmt --check` and `grep`) and
`cargo-harness-v1` (every lab carries an app-private verification harness, see
"Harness (cargo-harness-v1)"); every other capability it needs (`coursepack-v1`,
`lesson-illustrations-v1`) is added by the packager. No new exercise kind,
evidence kind or execution profile is introduced: the `compilerRun` evidence of
each lab gains the `harness` object that `cargo-harness-v1` defines.

Version 1.2.0 (QA-01) adds that harness to all 20 graded labs, so a lab can no
longer be passed by printing its success marker or by deleting the learner's own
assertions. Lesson IDs, lesson texts, starters and reference solutions are
unchanged; only the checks (and therefore the content digests) changed. Older
apps keep the 1.1.0 pack.

Version 1.1.0 adds ten lessons (a reading lesson that opens the course and nine
graded labs) and two units, `tokio-shared-state` and `tokio-patterns`. Every
1.0.0 lesson ID is unchanged; existing lessons only changed where the course
order changed (their `order`, their previous/next connections) and one sentence
in `tokio-runtime-block-on` that no longer held ("Every lesson adds the
primitive that problem needs" became "Most lessons add a primitive that problem
needs").

## Purpose

`concurrency` already has short lessons on the current-thread runtime, JoinSet,
Semaphore, watch shutdown, cancellation and blocking. This course goes deeper and
is built around one practical problem: **a producer that is faster than its
consumer**. Most primitives are introduced when that problem needs them, the
Shared State and Fan-out units cover the coordination tools a real service uses
next to its queues, and the final lab combines the pipeline primitives. The
course opens with a reading lesson on why Tokio exists, what a task costs next
to a thread (measured, see Measurements) and when not to use async.

| Unit | Lesson ID | Title | Kind | Check |
|---|---|---|---|---|
| Runtime and Tasks | `tokio-why-tokio` | Why Tokio, and When Not to Use Async | planned | reasoning |
| | `tokio-runtime-block-on` | The Runtime You Build Yourself | runnable | compilerRun |
| | `tokio-task-handles` | Own Every Task: JoinHandle and JoinSet | runnable | compilerRun |
| | `tokio-joinset-failures` | When a Task Fails: Errors, abort_all and AbortHandle | runnable | compilerRun |
| Queues and Limits | `tokio-bounded-channel` | A Bounded Queue and What Closing Means | runnable | compilerRun |
| | `tokio-measure-backpressure` | Where the Producer Waits | runnable | compilerRun |
| | `tokio-semaphore-concurrency` | Limit Work in Flight with a Semaphore | runnable | compilerRun |
| | `tokio-channel-batching` | Batching Messages with recv_many | runnable | compilerRun |
| Stopping Safely | `tokio-watch-shutdown` | Stop Signals with watch | runnable | compilerRun |
| | `tokio-cancel-safety` | What a Dropped Future Loses | runnable | compilerRun |
| | `tokio-blocking-in-async` | Blocking Code Stalls a Current-Thread Runtime | runnable | compilerRun |
| Shared State | `tokio-mutex-across-await` | Which Mutex? Holding a Lock Across .await | runnable | compilerRun |
| | `tokio-rwlock-config` | Many Readers, One Writer: RwLock | runnable | compilerRun |
| | `tokio-notify-wakeups` | Wake a Worker with Notify, Without Losing the Signal | runnable | compilerRun |
| | `tokio-once-cell-init` | Initialize Once for Many Callers: OnceCell | runnable | compilerRun |
| Fan-out, Pools and Retries | `tokio-broadcast-fanout` | Fan-out with broadcast and Lagging Receivers | runnable | compilerRun |
| | `tokio-worker-pool` | A Worker Pool: Fan-out and Fan-in | runnable | compilerRun |
| | `tokio-retry-budget` | Retries with an Attempt Budget | runnable | compilerRun |
| Requests, Debugging and the Final Lab | `tokio-oneshot-reply` | Request and Response with oneshot | runnable | compilerRun |
| | `tokio-stuck-task-debugging` | Finding a Stuck Task | runnable | compilerRun |
| | `tokio-desktop-runtime` | The Same Design on a Desktop Runtime | planned | reasoning |
| | `tokio-producer-consumer-lab` | Final Lab: Producer Faster than Consumer | runnable | compilerRun |

20 graded labs, 2 reasoning lessons. The two candidates from the 1.1.0 brief that
the 1.0.0 course already covers were not duplicated: "OwnedSemaphorePermit moved
into tasks" is `tokio-semaphore-concurrency` (its `spawn_job` takes the permit),
and "a request/response actor" is `tokio-oneshot-reply` (`counter_actor` with an
`mpsc` + `oneshot` API). `tokio-once-cell-init` and `tokio-channel-batching`
were added instead.

## On-device profile

Every lab is a Cargo project with exactly the qualified profile

```toml
tokio={version="=1.54.1",default-features=false,features=["rt","sync"]}
```

and a `Cargo.lock` in the same prepared-registry format as the shipped
`concurrency` Tokio projects (tokio 1.54.1 + pin-project-lite 0.2.17); it
differs between labs only in the package name and stays byte-identical under
`--locked` builds. Labs use
`Builder::new_current_thread().build()` + `block_on`, `tokio::spawn`,
`JoinSet` (`join_next`, `join_next_with_id`, `try_join_next`, `abort_all`),
`AbortHandle` and `task::Id`, `yield_now`, `mpsc` (including `recv_many`),
`oneshot`, `watch`, `broadcast`, `Semaphore` (including `try_acquire` +
`forget`), `Mutex`, `RwLock`, `Notify` and `OnceCell` only. There is no
`#[tokio::main]`, no `select!` (the labs that wait for two things use a
documented stop-first `std::future::poll_fn` instead), no `time`, `net`,
`rt-multi-thread` or `spawn_blocking`. Back-off in `tokio-retry-budget` and
batch flushing in `tokio-channel-batching` are expressed in scheduler turns or
queue state, and each lesson says what the desktop version would use instead.
Desktop-only material (multi-thread runtime, `select!`, timers, `spawn_blocking`,
tokio-console) is confined to `tokio-desktop-runtime`, whose example is labelled
"Desktop only" and has no device project. `tokio-why-tokio` is also a reading
lesson without a project, but its example uses only the device profile and is
verified natively and as wasm. Every lab explanation ends with the "Local Cargo
profile" paragraph used by the existing Tokio lessons.

Debugger content describes only what
`crabrix-poc/docs/local-rust-debugger-2026-10-27.md` documents: breakpoints,
Continue, Step over/into/out, Pause, Stop, call frames as the active poll stack,
bounded local previews, no Tokio task list, no watch expressions, Debug can
change timing, 30-minute pause expiry.

Terminal practice paragraphs use only commands the project terminal supports:
`cargo run`, `cargo test [filter]`, `cargo test -- --list`, `cargo tree`,
`cargo fmt --check`, `cat`, `grep -n`.

## Grading

Each lab check is `compilerRun` with
`expectedOutput: {kind: "contains", value: "<lesson-id>: ok"}`,
`requiresSourceChange: true` and
`requiredFiles: ["Cargo.toml", "Cargo.lock", "src/main.rs"]`. The starter stops
at a `todo!()` (or, in `tokio-cancel-safety` and `tokio-stuck-task-debugging`, a
deliberate bug the learner must find), so it cannot pass unchanged. All nine
1.1.0 labs stop at `todo!()`s whose messages print the relevant state. `main`
asserts the behaviour (orders, counts, bounds, nothing lost, nothing seen half
updated) before printing the success line, so the line appears only when the
implementation is right. Wrong solutions fail fast: labs whose plausible
mistakes would wait forever use bounded watchdogs (`finished_within`,
`drain_or_report`, the milestone race) instead of hanging until the execution
deadline; in 1.1.0 that is `tokio-channel-batching`, `tokio-notify-wakeups` and
`tokio-worker-pool`. Assertions check invariants where several solutions are
correct: `tokio-rwlock-config` accepts both "hold the write guard across the
validation" and "validate first, then write both fields", and
`tokio-channel-batching` checks order, the limit and the number of round trips
rather than one exact batch sequence. Each lab also ships `#[cfg(test)] mod
tests` with 2–4 `#[test]`s in `src/main.rs`, which the terminal's selected-entry
`cargo test` runs (no dev-dependencies, no `#[should_panic]`).

`tokio-why-tokio` and `tokio-desktop-runtime` are `planned` lessons with
`reasoning` evidence.

Mutants per 1.1.0 lab (each must compile and must not print the success line):

| Lab | Mutants |
|---|---|
| `tokio-joinset-failures` | no `abort_all` after the first error; returns at the first error without draining |
| `tokio-channel-batching` | buffer never cleared; limit ignored; only full batches written; a short batch taken as the end |
| `tokio-mutex-across-await` | guard dropped before the audit; deposit skipped when `try_lock` fails |
| `tokio-rwlock-config` | update split into two write sections; handlers take the write lock |
| `tokio-notify-wakeups` | waits before checking the list; gives up when the list is momentarily empty; closed flag checked first |
| `tokio-once-cell-init` | check-then-connect stampede; `unwrap` inside `get_or_init` |
| `tokio-broadcast-fanout` | `Lagged` treated as the end; skipped messages not counted |
| `tokio-worker-pool` | receiver lock held while processing; original result `Sender` kept |
| `tokio-retry-budget` | fatal failures retried; budget ignored; permit returned instead of spent; one attempt too many |

From 1.2.0 the `main` assertions and the success line are what the learner sees,
not what grades the lab: the harness described next is the authority, and
`expectedOutput` is kept for display. A learner who deletes their own marker line
still passes when the harness passes.

## Harness (cargo-harness-v1)

The contract is `crabrix-poc/docs/lesson-cargo-harness.md`. Each lab check has

```json
"harness": {"source": "<harness/<id>.rs>", "verdict": "<id>: verified"}
```

inside its `compilerRun` evidence (`requiredFiles` already lists `src/main.rs`).
For a graded Run the app compiles a private copy of the project: the single
column-0 `fn main()` of `src/main.rs` becomes `__crabrix_learner_main` under
`#[allow(dead_code)]`, `mod crabrix_check;` and a new `main` that calls the
learner's `main` and then `crabrix_check::run()` are appended, and
`src/crabrix_check.rs` is the harness with its one `println!("<id>: verified");`
rewritten to carry a fresh 32-hex-digit nonce. The attempt passes only when the
process succeeds and stdout ends with `"<id>: verified <nonce>\n"`; the learner's
files are never changed and Test, Check, Build, Debug and the terminal run them
as they are.

`harness/<id>.rs` (one per lab, 20 files) is a child module of the learner's
crate:

- It starts with `use super::*;` and exposes `pub fn run()`, which builds its
  own current-thread runtime and prints the verdict exactly once, as its last
  statement. It prints nothing else.
- It checks the behaviour the lesson promises by calling the functions and types
  the learner implements (for example `drain`, `gather`, `queued` and
  `close_and_drain`, `send_measured`, `process_all`, `write_batches`, `on_stop`,
  `fill_batch`, `checksum_cooperatively`, `deposit`, `apply_update`,
  `Jobs::submit`/`next_job`, `client`, `consume`, `worker`/`run_pool`,
  `call_with_retry`, `counter_actor`, `produce`/`shutdown`) with its own inputs,
  channels, consumers, producers and counters. It never reads what the learner's
  `main` printed or computed, and it does not trust learner constants or the
  lab's own watchdog helpers: `tokio-runtime-block-on` compares `EXPECTED` with
  the order it knows, `tokio-measure-backpressure` counts the full-queue waits
  itself, `tokio-rwlock-config` watches the config with `try_read` every turn
  while an update runs, `tokio-retry-budget` uses the limit of three attempts
  from the lesson, not `MAX_ATTEMPTS`. Where the lesson accepts several fixes the
  harness checks the invariant, not one implementation: "validate first, then
  write" passes `tokio-rwlock-config`, and both "a `WeakSender` in `Metrics`" and
  "drop the metrics before waiting" pass `tokio-stuck-task-debugging` (both were
  run).
- Every wait that a wrong solution could turn into a hang is bounded: a
  `bounded(turns, what, future)` helper polls the future once per scheduler turn
  (`yield_now`) and fails with `crabrix check: <what> was still waiting after
  <turns> scheduler turns`; spawned tasks are watched with `is_finished` loops.
  A task that panicked fails with `crabrix check: <what> did not complete`.
- Failures are `assert!`/`assert_eq!`/`panic!` messages starting with
  `crabrix check:`; the app shows the first such line. A starter's `todo!()`
  still fails with its own message.
- Every macro the harness relies on is called by path (`::std::assert!`,
  `::std::assert_eq!`, `::std::panic!`, `::std::matches!`, `::std::vec!`,
  `::std::pin::pin!`), and tokio and std items are imported with `::tokio::` and
  `::std::` paths, which take precedence over the glob import. A `macro_rules!`
  defined in the learner's `src/main.rs` is in textual scope inside the child
  module and would otherwise replace `assert!`: verification showed that a wrong
  solution redefining `assert!`/`assert_eq!` as no-ops passes a harness that
  calls them unqualified, and fails these harnesses. The verdict line is the
  plain `println!` the contract specifies; shadowing it gains nothing, because
  it runs only after every check passed and the learner cannot know the nonce.
- It stays inside the device profile: tokio `=1.54.1` with `rt` + `sync` only,
  the same `Cargo.lock`, no new dependency.

No starter or solution API had to change: every lab already exposes the
functions the harness needs to check its promise independently.

`verify.py` applies the app's transform exactly (same `fn main()` line rule, same
appended text, same verdict rewrite, a fresh `secrets.token_hex(16)` nonce for
each attempt) and records, natively and as `wasm32-wasip1` under the WASI
runtime, for every lab:

| Category | Variant | Must |
|---|---|---|
| `reference` | the reference solution | pass; verdict printed once; marker printed |
| `referenceWithoutMarker` | the reference with its `<id>: ok` statement deleted | pass |
| `starter` | the unchanged starter | fail |
| `mutant` | every mutant listed in `verify.py` | fail |
| `markerForgery` | the starter and every mutant with `main` reduced to `println!("<id>: ok")` | fail although the marker is printed |
| `assertionRemoval` | every mutant (the starter for the two labs without mutants, whose starter is the complete buggy program) with each `assert!`/`assert_eq!`/`assert_ne!`/`panic!` statement deleted from `main` | fail |
| `earlyExit` | the reference whose `main` then prints `<id>: verified` and calls `std::process::exit(0)` | fail although it exits 0 |
| `macroShadowing` | the last mutant (or the buggy starter) with `main` reduced to the marker and `assert!`/`assert_eq!`/`assert_ne!` redefined as no-op `macro_rules!` | fail although the marker is printed |

Every variant must compile, and `Cargo.lock` must stay byte-identical under
`--locked`; each harness must be rustfmt-clean and identical to the shipped
`evidence.harness`. `verification.json` keeps, per lab, a `harness` record with
every variant's native and wasm outcome (exit code, whether it passed, verdict
count, whether the marker was printed, the first `crabrix check:` line, the
stdout tail with the nonce masked) and a top-level `harnessSummary` with counts
by category and `allPassed`.

## Measurements

`tokio-why-tokio` quotes two measurements and nothing else.

**Idle tasks versus idle threads** (measured for this revision). `bench/` is a
desktop-only Cargo project (`tokio =1.54.1` with `rt`, `rt-multi-thread`,
`sync`; release profile; `Cargo.lock` checked in) and `bench/run.py` runs it and
writes `bench/results.json`. Method: one fresh process per run, five runs per
configuration, medians reported. Each unit increments a counter and waits on one
shared release signal: a `tokio::sync::Notify` for tasks (`tokio::spawn`,
`JoinHandle`s kept in a `Vec`), a `Mutex` + `Condvar` for threads
(`std::thread::Builder::spawn`, Rust's default 2 MiB stack). Resident set size
is read with `ps -o rss=` for the process itself 300 ms after the runtime exists
(or before any thread) and again 300 ms after every unit has started; the
difference divided by the live units is the per-unit cost. All units are then
released and joined.

Machine and versions: Apple M4 (10 cores), 24 GB, macOS 27.2,
`kern.num_taskthreads` 6144, rustc 1.99.0 (b940084d7 2026-09-28), tokio 1.54.1,
1 December 2026.

| Configuration | Live units | RSS added | Per unit | Time to start all |
|---|---|---|---|---|
| tasks, current-thread, 10,000 | 10,000 | 2.7 MiB | 287 B | 1.9 ms |
| tasks, multi-thread, 10,000 | 10,000 | 2.6 MiB | 272 B | 3.6 ms |
| tasks, current-thread, 100,000 | 100,000 | 26.2 MiB | 274 B | 14.3 ms |
| tasks, multi-thread, 100,000 | 100,000 | 25.3 MiB | 266 B | 34.2 ms |
| tasks, current-thread, 1,000,000 | 1,000,000 | 262.5 MiB | 275 B | 144.5 ms |
| threads, 1,000 | 1,000 | 18.3 MiB | 19,218 B | 16.9 ms |
| threads, 5,000 | 5,000 | 90.9 MiB | 19,058 B | 141.2 ms |
| threads, 10,000 requested | 6,143 | 111.7 MiB | 19,064 B | 258.3 ms |

10,000 threads cannot be started on this machine: in every run the 6,144th
spawn failed with "Resource temporarily unavailable (os error 35)", matching
`kern.num_taskthreads` = 6144 (6,143 spawned threads plus the main thread).
Resident memory does not include the threads' reserved but untouched stack
address space.

**Axum versus Next.js** (provided by the course owner, not re-measured here):
on 1 December 2026, on the same Apple M4 Mac, a small Axum service on Tokio and
a Next.js 15 server each served one JSON endpoint under `ab` (20,000 requests,
concurrency 50). Idle RSS 2.9 MB vs 180 MB; RSS under load 3.1 MB vs 288 MB;
21,176 vs 1,845 requests per second; CPU time 0.68 s vs 9.42 s. The lesson
presents it as per-request runtime overhead on one endpoint and one machine,
not as a verdict on either framework.

Ecosystem claims in `tokio-why-tokio` were checked against: axum 0.8.9's
`Cargo.toml` (default `tokio` feature enables `tokio/net`, `tokio/rt` and
hyper-util), hyper 1.13's runtime-agnostic design, the tonic, sqlx, smol and
async-std READMEs (async-std: "has been discontinued; use smol instead"), the
Node.js guide "Don't Block the Event Loop" and the Go 1.14 release notes
(asynchronous preemption). Tokio API behaviour (FIFO `Mutex`, fair `RwLock`,
one stored `Notify` permit, `OnceCell::get_or_try_init` retry semantics,
`broadcast` lag cursor, `recv_many` cancel safety) was checked against the
tokio 1.54.1 source documentation.

## Files

- `author.py` writes `courses/tokio` from `lessons_*.py`, `starters/` and the
  shared Cargo profile; it renders each lesson map with
  `tools/complete_lesson_illustrations.render_rust` (the same renderer the tool
  uses for every non-bridge lesson). Then run
  `python3 tools/recompute_digests.py tokio`.
- `lessons_runtime.py`, `lessons_queues.py`, `lessons_stopping.py`,
  `lessons_shared.py`, `lessons_patterns.py`, `lessons_capstone.py` — the
  lesson texts, one module per unit.
- `starters/<id>.rs` — shipped as `projects/<id>/src/main.rs`.
- `solutions/<id>.rs` — reference solutions (not shipped).
- `harness/<id>.rs` — the app-private check of each lab (cargo-harness-v1),
  shipped inside `checks/<id>.json` as `evidence.harness.source`.
- `verify.py` → `verification.json`: for every lab, the solution runs natively,
  passes `cargo test`, builds for `wasm32-wasip1` and prints the success line
  under a WASI runtime; the starter compiles but does not print it (native and
  wasm) and fails `cargo test`; every mutant (a plausible wrong solution)
  compiles and does not print it; `Cargo.lock` stays byte-identical under
  `--locked`; sources are rustfmt-clean. Then the harness variants of
  "Harness (cargo-harness-v1)" run natively and as wasm. `--jobs N` (default 4)
  verifies N labs at once, each with its own target directory; `--only <id>...`
  checks some labs and prints instead of writing the report. Every lesson's `exampleCode` is compiled
  and run (device examples natively and as wasm, the desktop example with
  tokio's `full` features).
- `bench/` — the desktop measurement quoted by `tokio-why-tokio` (see
  Measurements); not part of the CoursePack.

## Known follow-ups outside this course

- The "Local Cargo profile" paragraph of every lab still says the lesson
  completes when Run prints `<id>: ok`. With the harness that is true for an
  honest solution but no longer the whole rule (the hidden check must pass too,
  and a learner who renames a lab function gets a compile error from
  `src/crabrix_check.rs`). The lesson texts were left unchanged in 1.2.0; a
  sentence such as "Crabrix then runs its own check of the lab's functions, so
  keep their names and signatures" could be added together with the SQLite and
  Axum courses.

- Hard-coded Academy lesson counts in `tests/test_coursepack.py`,
  `tests/test_editorial_quality.py`, `tests/test_recall_questions.py` and the
  coverage guard at the end of `tools/complete_lesson_illustrations.py` are 833
  (799 + the 34 lessons of the 1.0.0 Tokio, SQLite and Axum courses). Tokio
  1.1.0 adds 10 lessons, so they become 843 if no other course changes.
- The app's pre-install catalog preview and course ordering
  (`LearningHubView.preview`, `order`, `courseIconAsset`) have no entry for
  `tokio`, so it shows the generic fallback until the app adds one.
