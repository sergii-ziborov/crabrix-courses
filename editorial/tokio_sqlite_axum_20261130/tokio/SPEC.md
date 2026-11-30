# Tokio in Practice — course specification (30 November 2026)

Course ID `tokio`, content version 1.0.0, editorial revision
`tokio_sqlite_axum_20261130`. Twelve lessons in four units, theme `concurrency`,
order 10. The pack requires Crabrix 1.1.8 and `workflow-terminal-v1` (lessons
send the learner to the in-app terminal for `cargo test`, `cargo tree`,
`cargo fmt --check` and `grep`); every other capability it needs
(`coursepack-v1`, `lesson-illustrations-v1`) is added by the packager. No new
capability, exercise kind, evidence kind or execution profile is introduced.

## Purpose

`concurrency` already has short lessons on the current-thread runtime, JoinSet,
Semaphore, watch shutdown, cancellation and blocking. This course goes deeper and
is built around one practical problem: **a producer that is faster than its
consumer**. Each primitive is introduced when that problem needs it, and the
final lab combines all of them:

| Unit | Lesson ID | Title | Kind | Check |
|---|---|---|---|---|
| Runtime and Tasks | `tokio-runtime-block-on` | The Runtime You Build Yourself | runnable | compilerRun |
| | `tokio-task-handles` | Own Every Task: JoinHandle and JoinSet | runnable | compilerRun |
| Queues and Limits | `tokio-bounded-channel` | A Bounded Queue and What Closing Means | runnable | compilerRun |
| | `tokio-measure-backpressure` | Where the Producer Waits | runnable | compilerRun |
| | `tokio-semaphore-concurrency` | Limit Work in Flight with a Semaphore | runnable | compilerRun |
| Stopping Safely | `tokio-watch-shutdown` | Stop Signals with watch | runnable | compilerRun |
| | `tokio-cancel-safety` | What a Dropped Future Loses | runnable | compilerRun |
| | `tokio-blocking-in-async` | Blocking Code Stalls a Current-Thread Runtime | runnable | compilerRun |
| Requests, Debugging and the Final Lab | `tokio-oneshot-reply` | Request and Response with oneshot | runnable | compilerRun |
| | `tokio-stuck-task-debugging` | Finding a Stuck Task | runnable | compilerRun |
| | `tokio-desktop-runtime` | The Same Design on a Desktop Runtime | planned | reasoning |
| | `tokio-producer-consumer-lab` | Final Lab: Producer Faster than Consumer | runnable | compilerRun |

## On-device profile

Every lab is a Cargo project with exactly the qualified profile

```toml
tokio={version="=1.54.1",default-features=false,features=["rt","sync"]}
```

and a `Cargo.lock` in the same prepared-registry format as the shipped
`concurrency` Tokio projects (tokio 1.54.1 + pin-project-lite 0.2.17). Labs use
`Builder::new_current_thread().build()` + `block_on`, `tokio::spawn`, `JoinSet`,
`yield_now`, `mpsc`, `oneshot`, `watch` and `Semaphore` only. There is no
`#[tokio::main]`, no `select!` (the labs that wait for two things use a
documented stop-first `std::future::poll_fn` instead), no `time`, `net`,
`rt-multi-thread` or `spawn_blocking`. Desktop-only material (multi-thread
runtime, `select!`, timers, `spawn_blocking`, tokio-console) is confined to
`tokio-desktop-runtime`, whose example is labelled "Desktop only" and has no
device project. Every lab explanation ends with the "Local Cargo profile"
paragraph used by the existing Tokio lessons.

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
deliberate bug the learner must find), so it cannot pass unchanged. `main`
asserts the behaviour (orders, counts, bounds, nothing lost) before printing the
success line, so the line appears only when the implementation is right.
Wrong solutions fail fast: labs whose plausible mistakes would wait forever use
bounded watchdogs (`finished_within`, `drain_or_report`, the milestone race)
instead of hanging until the execution deadline. Each lab also ships
`#[cfg(test)] mod tests` with 2–4 `#[test]`s in `src/main.rs`, which the
terminal's selected-entry `cargo test` runs (no dev-dependencies, no
`#[should_panic]`).

`tokio-desktop-runtime` is a `planned` lesson with `reasoning` evidence.

## Files

- `author.py` writes `courses/tokio` from `lessons_*.py`, `starters/` and the
  shared Cargo profile; it renders each lesson map with
  `tools/complete_lesson_illustrations.render_rust` (the same renderer the tool
  uses for every non-bridge lesson). Then run
  `python3 tools/recompute_digests.py tokio`.
- `starters/<id>.rs` — shipped as `projects/<id>/src/main.rs`.
- `solutions/<id>.rs` — reference solutions (not shipped).
- `verify.py` → `verification.json`: for every lab, the solution runs natively,
  passes `cargo test`, builds for `wasm32-wasip1` and prints the success line
  under a WASI runtime; the starter compiles but does not print it (native and
  wasm) and fails `cargo test`; every mutant (a plausible wrong solution)
  compiles and does not print it; `Cargo.lock` stays byte-identical under
  `--locked`; sources are rustfmt-clean. Every lesson's `exampleCode` is compiled
  and run (device examples natively and as wasm, the desktop example with
  tokio's `full` features).

## Known follow-ups outside this course

- Hard-coded Academy lesson counts (799 non-bridge lessons) in
  `tests/test_coursepack.py`, `tests/test_editorial_quality.py`,
  `tests/test_recall_questions.py` and the coverage guard at the end of
  `tools/complete_lesson_illustrations.py` become 811 with this course.
- The app's pre-install catalog preview and course ordering
  (`LearningHubView.preview`, `order`, `courseIconAsset`) have no entry for
  `tokio`, so it shows the generic fallback until the app adds one.
