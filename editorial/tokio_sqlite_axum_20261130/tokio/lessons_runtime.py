"""Unit 1: why Tokio, the runtime you build yourself, and the tasks you own."""

RUNTIME_BLOCK_ON = {
    "id": "tokio-runtime-block-on",
    "lab": True,
    "title": "The Runtime You Build Yourself",
    "concept": "Builder::new_current_thread, block_on, and when a spawned task runs",
    "minutes": 18,
    "summary": "On the device you write the two lines `#[tokio::main]` would generate, and you learn exactly when a spawned task gets its first turn.",
    "rule": "A spawned task only queues work; on a current-thread runtime it runs when the running code reaches an `.await` that waits.",
    "explanation": [
        "A future does nothing until something polls it, and Tokio's runtime is that something. On a desktop you usually write `#[tokio::main]`: a macro that builds a runtime and calls `block_on` with the body of `main`. The device profile compiles Tokio without its `macros` feature, so you write those two steps yourself. `Builder::new_current_thread().build()` creates a runtime whose scheduler runs on the calling thread, and `runtime.block_on(future)` drives that future to completion and returns its output. This is not a workaround: it is what the attribute expands to with `flavor = \"current_thread\"`, and the same two lines are useful on a desktop in tests or in a synchronous program that needs async for one part.",
        "This course is built around one practical problem: a producer that is faster than its consumer. Most lessons add a primitive that problem needs, and the final lab combines them. The labs start here, because every later behaviour (where the producer waits, when the worker sees a stop signal, who gets a lock first) follows from how the scheduler hands out turns.",
        "`tokio::spawn` does not start anything running. It places the task in the runtime's queue and returns a `JoinHandle`. On a current-thread runtime there is exactly one thread, and while your code is running that thread is busy. The spawned task gets its first poll only when the current future returns `Poll::Pending` at an `.await` that really waits: `yield_now().await`, a `recv` on an empty channel, a `send` on a full one, or awaiting the `JoinHandle` itself. That is why the lab's trace has \"main: spawned\" before \"task: runs\". It is also why a stretch of code with no waiting `.await` stalls every other task, which a later lesson measures.",
        "`tokio::task::yield_now()` returns `Pending` exactly once and puts the current task at the back of the queue. Tokio defers that wakeup until the scheduler has polled the other ready tasks, so a yielding task does not immediately win its turn back. In this profile, without timers or threads, `yield_now` is the basic tool for cooperative progress, and the lab uses it to make the order of events visible.",
        "Three rules prevent the usual surprises. `tokio::spawn` needs a runtime context: called outside `block_on` (or outside a task) it panics with \"must be called from the context of a Tokio 1.x runtime\". It requires the future to be `Send + 'static` even on a current-thread runtime, because the API is the same for both flavours; for `!Send` futures Tokio has `LocalSet` and `spawn_local`. And when `block_on` returns, unfinished tasks are not completed: they stay in the runtime and are dropped (cancelled) when the runtime is dropped. If a task's result or its side effects matter, await its handle inside `block_on`.",
        "The lab has two TODOs. First implement `build_runtime`. Then, before you run anything, replace the four \"?\" entries in `EXPECTED` with the order in which you predict the events happen. Run prints the real order, and the assertion tells you whether your model of the scheduler matches it. Only a correct runtime and a correct prediction print the success line.",
        "Terminal practice: `cargo run` prints the trace; `cargo test` runs both unit tests in `src/main.rs`; `cargo test spawned` runs only the test whose name contains \"spawned\". `cargo tree` shows that the dependency graph is just `tokio` 1.54.1 and `pin-project-lite`, and `cat Cargo.toml` shows the two enabled features.",
    ],
    "example": """use tokio::runtime::Builder;

async fn answer() -> u32 {
    tokio::task::yield_now().await;
    42
}

fn main() {
    // What #[tokio::main(flavor = "current_thread")] writes for you.
    let runtime = Builder::new_current_thread()
        .build()
        .expect("runtime");
    let value = runtime.block_on(async {
        let task = tokio::spawn(answer());
        // The task is only queued: this thread is busy right here.
        task.await.unwrap()
    });
    assert_eq!(value, 42);
    println!("block_on returned {value}");
}
""",
    "example_caption": "The builder and `block_on` replace the attribute macro; the spawned task runs once `main` awaits its handle.",
    "practice": """rt.block_on(async {
    let task = tokio::spawn(async {
        println!("task");
    });
    println!("main: before await");
    task.await.unwrap();
    println!("main: after await");
});""",
    "task": "Open the project. Implement `build_runtime` with `Builder::new_current_thread()`. Then replace the four \"?\" entries in `EXPECTED` with your predicted order of events, before running. Run (the Run button or `cargo run` in the terminal) until it prints `tokio-runtime-block-on: ok`, then run `cargo test`.",
    "success": "Run prints the four events in the order you predicted and `tokio-runtime-block-on: ok`; `cargo test` passes both tests.",
    "question": "On a current-thread runtime, when does a task created with `tokio::spawn` get its first poll?",
    "answers": [
        "Immediately, before `spawn` returns",
        "When the code that is running reaches an `.await` that waits, so the scheduler can run queued tasks",
        "Only after `block_on` has returned",
        "On a separate OS thread that Tokio starts for it",
    ],
    "correct": 1,
    "feedback": "Spawning only queues the task. The single thread runs it when the current future returns `Pending`, for example at `yield_now().await` or while awaiting the `JoinHandle`.",
    "recall": [
        {"question": "Which two calls replace `#[tokio::main(flavor = \"current_thread\")]` in the device profile?",
         "answer": "`Builder::new_current_thread().build()` creates a runtime that schedules on the calling thread, and `runtime.block_on(future)` runs the future to completion, polling spawned tasks while it waits.",
         "code": "let rt = tokio::runtime::Builder::new_current_thread()\n    .build()\n    .unwrap();\nlet out = rt.block_on(async { 1 + 1 });"},
        {"question": "A spawned task has not finished when `block_on` returns and the runtime is dropped. What happens to it?",
         "answer": "It never completes. Dropping the runtime drops the task at its current await point, so it is cancelled. Await its `JoinHandle` inside `block_on` when its result or side effects matter."},
    ],
    "misconception": "`tokio::spawn` starts the task right away, the way `std::thread::spawn` starts a thread.",
    "correction": "Spawning only queues the task. On a current-thread runtime it runs when the running future returns `Pending` at an `.await` that waits.",
    "trace": [
        ("Build", "`Builder::new_current_thread().build()` creates a scheduler that runs on this thread; nothing is polled yet."),
        ("Spawn", "`tokio::spawn` queues the task and returns a `JoinHandle`; the trace records \"main: spawned\" first."),
        ("Yield", "`yield_now().await` returns `Pending`, so the scheduler polls the queued task: \"task: runs\"."),
        ("Join", "Main resumes, awaits the handle, which is already complete, and `block_on` returns 42."),
    ],
    "transfer": "Delete the `yield_now().await` line in `scenario`, predict the new order of the four events, then run. Explain why awaiting the `JoinHandle` still lets the task run before \"main: joined\".",
}

TASK_HANDLES = {
    "id": "tokio-task-handles",
    "lab": True,
    "title": "Own Every Task: JoinHandle and JoinSet",
    "concept": "Completion order, cancellation, detached tasks and panics",
    "minutes": 20,
    "summary": "Every spawned task needs an owner that collects its result or its error; `JoinSet` is that owner for a group.",
    "rule": "Await or own every task you spawn: a dropped `JoinHandle` detaches the task, and a dropped `JoinSet` aborts its tasks.",
    "explanation": [
        "`tokio::spawn` returns a `JoinHandle<T>`. It is a future whose output is `Result<T, JoinError>`: `Ok` with the task's value, or an error when the task was cancelled or (on a desktop) panicked. Dropping a `JoinHandle` does not cancel anything. The task is detached and keeps running, and its value and any error are discarded. That is how tasks leak: work nobody waits for, and failures nobody sees. Call `handle.abort()` when you want the task gone.",
        "A `JoinSet<T>` owns a group of tasks. `set.spawn(future)` returns an `AbortHandle` for that task, and `set.join_next().await` returns the next result in completion order (not spawn order), or `None` once the set is empty. Dropping the set aborts every task still in it, `abort_all()` does the same while keeping the set, and `shutdown().await` aborts and then waits for all of them. Use a `JoinSet` when the lifetime of some tasks should be bounded by an owner: the final lab keeps the worker's in-flight jobs in one.",
        "Cancellation is cooperative. `abort()` marks the task, and the task is dropped the next time it would be polled: at its current `.await`, or before its first poll if it never started. Code between two awaits is never interrupted. The `JoinError` then answers `is_cancelled()`. Aborting a task that already finished has no effect, and its result is still `Ok`.",
        "Panics differ between a desktop and the device. With the default `panic=unwind`, Tokio catches a panic inside a task: its handle yields an error whose `is_panic()` is true, and `into_panic()` hands you the payload to resume or log. The device profile compiles with `panic=abort`, so any panic in any task ends the whole program at once and no `JoinError` is ever produced. On the device, return `Result` from tasks for failures you expect, and treat a panic as a bug.",
        "The lab spawns four jobs that need 3, 0, 2 and 1 extra scheduler turns, plus a fifth task that would wait forever and is aborted at once. The scheduler polls ready tasks in turn, so the job needing no extra turn finishes first and the one needing three finishes last. Implement `drain`: loop on `join_next`, push each `Ok` value in arrival order, count cancelled tasks, and re-raise any other error. The expected completion order is `[1, 3, 2, 0]` with one cancellation.",
        "Terminal practice: `cargo test -- --list` lists the four unit tests without running them, and `cargo test dropping` runs only the two tests that show what dropping a handle and dropping a set do. Read those two tests: they are the shortest proof of the difference between detaching and aborting.",
    ],
    "example": """use tokio::runtime::Builder;
use tokio::task::JoinSet;

fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let handle = tokio::spawn(async { 2 + 2 });
        assert_eq!(handle.await.unwrap(), 4);

        let mut set = JoinSet::new();
        for n in 1..=3u32 {
            set.spawn(async move { n * 10 });
        }
        let forever = set.spawn(std::future::pending::<u32>());
        forever.abort();
        let (mut sum, mut cancelled) = (0, 0);
        while let Some(result) = set.join_next().await {
            match result {
                Ok(value) => sum += value,
                Err(e) if e.is_cancelled() => cancelled += 1,
                Err(e) => panic!("task failed: {e}"),
            }
        }
        println!("sum {sum}, cancelled {cancelled}");
    });
}
""",
    "example_caption": "One awaited `JoinHandle`, then a `JoinSet` drained with `join_next`: three values arrive and one aborted task reports a cancellation.",
    "practice": """let handle = tokio::spawn(async {
    expensive_report().await
});
drop(handle);
// Is the report still produced?
// Who sees its error if it fails?""",
    "task": "Implement `drain` in the project: loop on `join_next`, collect `Ok` values in arrival order, count `JoinError`s that are cancellations, and re-raise anything else. Run until it prints `tokio-task-handles: ok`, then run `cargo test`.",
    "success": "Run prints `completion order: [1, 3, 2, 0], cancelled: 1` and `tokio-task-handles: ok`; all four unit tests pass.",
    "question": "You `drop` a `JoinHandle` without awaiting it. What happens to its task?",
    "answers": [
        "It keeps running detached; its value and any error are discarded",
        "It is cancelled at its next `.await`",
        "The runtime waits for it before `block_on` returns",
        "Nothing can happen: dropping a `JoinHandle` does not compile",
    ],
    "correct": 0,
    "feedback": "A `JoinHandle` observes a task, it does not own it. Dropping it detaches the task; use `abort()` to cancel, or put the task in a `JoinSet` whose drop aborts it.",
    "recall": [
        {"question": "In what order does `JoinSet::join_next` return results, and what does it return when the set is empty?",
         "answer": "In completion order: whichever task finishes first comes first, regardless of spawn order. When no tasks are left it returns `None`, which ends a `while let Some(result)` loop."},
        {"question": "Why can't the device profile turn a panicking task into a `JoinError`?",
         "answer": "The device compiles with `panic=abort`: a panic ends the whole program immediately, so nothing is caught. Only a desktop build with `panic=unwind` yields a `JoinError` whose `is_panic()` is true. On the device, return `Result` for expected failures."},
    ],
    "misconception": "Dropping a `JoinHandle` cancels its task, the way dropping a future cancels the future.",
    "correction": "A `JoinHandle` only observes a task. Dropping it detaches the task, which keeps running; `abort()` or dropping an owning `JoinSet` cancels it.",
    "trace": [
        ("Spawn four jobs", "Jobs 0 to 3 need 3, 0, 2 and 1 extra turns; the pending fifth task is aborted before its first poll."),
        ("First round", "Job 1 finishes on its first poll; the others yield. The aborted task is dropped instead of polled, and `join_next` reports it as cancelled."),
        ("Later rounds", "Job 3 finishes next, then job 2, then job 0, so `join_next` yields 1, 3, 2, 0."),
        ("Empty set", "`join_next` returns `None`, `drain` returns `([1, 3, 2, 0], 1)` and main prints the success line."),
    ],
    "transfer": "Give job 0 zero extra turns and job 1 three, predict the new completion order, and run. Then replace `stuck.abort()` with nothing and explain why `drain` would never return.",
}


WHY_TOKIO = {
    "id": "tokio-why-tokio",
    "lab": False,
    "title": "Why Tokio, and When Not to Use Async",
    "concept": "Where Tokio sits in a Rust service, what a task costs next to a thread, and work that does not belong in async",
    "minutes": 15,
    "summary": "Tokio is the runtime under most Rust network services. A waiting task costs a few hundred bytes, a thread tens of kilobytes; neither makes CPU-bound work faster.",
    "rule": "Use async for many things that wait at once; move CPU-bound work to threads, and keep tasks short between awaits.",
    "explanation": [
        "This is a reading lesson. Its example runs on the device, but there is no project to change: read the measurements, compare them with what you know from other languages, and answer the question.",
        "Rust's `async fn` compiles to a future: a state machine that does nothing until something polls it. The language and the standard library ship no runtime that polls futures, waits for sockets or keeps timers. Tokio is that runtime: a scheduler that runs futures as tasks, drivers for network I/O and timers, and the coordination primitives this course uses (channels, `Semaphore`, `Mutex`, `Notify`). On the device you use only its scheduler and `sync` module; a server additionally uses its I/O driver, timers and worker threads.",
        "You rarely call Tokio directly in a web service, yet almost everything runs on it. Axum's default `tokio` feature enables Tokio's `net` and `rt` features and hyper-util, so `axum::serve` accepts connections as Tokio tasks. Hyper, the HTTP implementation under Axum, reqwest and Tonic, is runtime-agnostic through its own executor traits; hyper-util supplies the Tokio side. Tonic describes itself as built on the Tokio stack with an HTTP/2 implementation based on hyper, reqwest's async client uses Tokio, and sqlx runs on Tokio with its `runtime-tokio` feature. Every request handler is therefore a Tokio task, and everything in this course (bounded queues, locks across `.await`, cancellation, blocking code) applies to it directly.",
        "What does a task cost? A desktop benchmark in this course's editorial folder spawned idle units that each wait for one release signal, and read the process's resident memory with `ps` (Apple M4, macOS 27.2, Rust 1.99, Tokio 1.54.1 release build, median of five runs). On a current-thread runtime, 10,000 idle Tokio tasks added 2.7 MiB; 100,000 added 26.2 MiB; 1,000,000 added 262.5 MiB and started in 145 ms. That is 266 to 287 bytes per task in every run configuration, including the `JoinHandle` kept for each, and the multi-thread runtime gave the same figures within a few percent. Idle OS threads cost about 19 KB of resident memory each: 1,000 threads added 18.3 MiB and 5,000 added 90.9 MiB. 10,000 threads could not be measured at all: macOS refused the 6,144th thread of the process (`kern.num_taskthreads` is 6144 on that machine) after 6,143 had started. Each thread also reserves a 2 MiB stack of address space, Rust's default, which resident memory does not count until it is touched. Per waiting unit, the task was roughly 70 times smaller.",
        "The difference comes from the design. A task is a heap-allocated state machine as large as the future's state at its widest await, plus a small header; a thread is a kernel object with its own stack. That is why a server keeps one task per connection, even with 100,000 mostly idle connections. A second measurement on the same Mac on 1 December 2026 compared a small Axum service on Tokio with a Next.js 15 server, each serving one JSON endpoint (ab, 20,000 requests, concurrency 50): Axum used 2.9 MB idle and 3.1 MB under load against 180 MB and 288 MB, served 21,176 requests per second against 1,845, and used 0.68 s of CPU against 9.42 s. Read it for what it is: the per-request overhead of two runtimes on one endpoint and one machine, not a verdict on what each framework offers.",
        "How Tokio compares, in claims you can check. smol describes itself as \"a small and fast async runtime\" assembled from smaller crates; libraries written against Tokio's types need Tokio, and smol's README points to the async-compat adapter for them, so in practice the ecosystem you use decides. async-std has been discontinued: its README says to use smol instead, so new code should not start on it. Node.js runs JavaScript callbacks on one event loop thread and uses libuv's worker pool for file system calls, `dns.lookup` and some crypto and zlib work, so a CPU-heavy callback delays every request in that process; Tokio's default runtime runs tasks on one worker thread per core. Go schedules goroutines onto OS threads with small, growable stacks, and since Go 1.14 it can preempt a goroutine that loops without function calls. Tokio cannot: scheduling is cooperative, and a task gives its worker back only at an `.await` that waits.",
        "When not to use async: CPU-bound work gains nothing from it. Hashing passwords, resizing images, compressing, parsing a large file or running a simulation need CPU cores, not waiting. Inside a Tokio service, run such work on `spawn_blocking` (desktop), a rayon pool or a dedicated thread, and await the result over a `oneshot`. A command-line tool that does one thing at a time, or a program with a handful of connections, is often simpler with plain threads. And a library with only blocking calls (`std::fs`, a synchronous database driver) must be called from a blocking thread, not from a task. Async pays off when most of the time is spent waiting on many things at once.",
        "The device profile of this course uses only the current-thread scheduler and `sync`: no I/O driver, no timers, no worker threads. What you practise in the labs (when a task runs, what an `.await` gives back, how waiting is bounded) is exactly how handler tasks behave on a server, minus the parallelism.",
    ],
    "example": """use std::sync::Arc;
use tokio::runtime::Builder;
use tokio::sync::watch;
use tokio::task::JoinSet;

fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let (open, gate) = watch::channel(false);
        let gate = Arc::new(gate);
        let mut tasks = JoinSet::new();
        for id in 0..10_000u32 {
            let mut gate = gate.as_ref().clone();
            // A small state machine on the heap, not a thread with a stack.
            tasks.spawn(async move {
                let _ = gate.wait_for(|open| *open).await;
                id % 7
            });
        }
        println!("{} tasks waiting on one thread", tasks.len());
        open.send(true).unwrap();
        let mut checksum = 0;
        while let Some(done) = tasks.join_next().await {
            checksum += done.unwrap();
        }
        println!("all released, checksum {checksum}");
    });
}
""",
    "example_caption": "Ten thousand tasks wait for one signal on a single thread; one `send(true)` releases them all and `join_next` collects every result.",
    "practice": """async fn upload(body: Bytes) -> Json<Thumb> {
    let image = decode(&body);       // 40 ms of CPU
    let thumb = resize(&image, 128); // 25 ms of CPU
    store.put(&thumb).await;         // network: waits
    Json(thumb)
}""",
    "task": "Read the measurements and comparisons, then answer the question. For extra practice, mark each line of the practice code as waiting or computing and decide where each part should run.",
    "success": "You can say what Tokio adds to Rust, quote what an idle task and an idle thread cost on the measured Mac, and name the work that belongs off the async workers.",
    "question": "An Axum handler hashes every uploaded password with a memory-hard function that takes about 50 ms of CPU. What should change?",
    "answers": [
        "Nothing: Tokio preempts the handler, so other requests keep flowing",
        "Wrap the hash in `tokio::spawn`, so it runs as its own task",
        "Run the hash on a blocking thread pool (`spawn_blocking` or rayon) and await the result, so the runtime's workers keep serving requests",
        "Move the service to async-std, which runs CPU work on separate threads automatically",
    ],
    "correct": 2,
    "feedback": "Async helps while waiting, not while computing. A task that computes for 50 ms holds a worker for 50 ms, and `tokio::spawn` only moves it to another worker; a blocking pool keeps the async workers free.",
    "recall": [
        {"question": "On the measured Apple M4, what did 10,000 idle Tokio tasks cost, and what happened with 10,000 OS threads?",
         "answer": "The tasks added about 2.7 MiB of resident memory, under 300 bytes each. Idle threads cost about 19 KB each (90.9 MiB for 5,000), and macOS refused the 6,144th thread of the process, so 10,000 threads could not be started at all."},
        {"question": "Which parts of a typical Rust web stack run on Tokio, and what does that mean for handler code?",
         "answer": "Axum's `serve` (through hyper-util), Tonic, reqwest's async client and sqlx with `runtime-tokio` all run as Tokio tasks. A handler that blocks or computes for long between awaits holds a runtime worker and delays other requests."},
    ],
    "misconception": "Async makes code faster, so CPU-heavy work should be async too.",
    "correction": "Async lets one thread wait for many things at once. CPU-bound work needs cores: run it on a blocking pool or rayon and await the result.",
    "trace": [
        ("Spawn", "The example spawns 10,000 tasks; each waits in `wait_for` as a small state machine, not as a thread with its own stack."),
        ("Measure", "In the desktop benchmark, 10,000 idle tasks added 2.7 MiB of resident memory; 5,000 idle threads added 90.9 MiB."),
        ("Limit", "macOS refused the 6,144th thread of one process, while 1,000,000 tasks started in 145 ms."),
        ("Release", "`send(true)` wakes every task, `join_next` collects 10,000 results, and one thread did all of it."),
    ],
    "transfer": "List what one request in a service you know does. Mark each step as waiting (network, database, another service) or computing (hashing, parsing, compressing), decide which steps stay in the Tokio task and which move to a blocking pool, and estimate how many idle connections the service must hold.",
}

JOINSET_FAILURES = {
    "id": "tokio-joinset-failures",
    "lab": True,
    "title": "When a Task Fails: Errors, abort_all and AbortHandle",
    "concept": "Result-returning tasks, join_next_with_id, fail-fast cancellation, and naming tasks by Id",
    "minutes": 22,
    "summary": "A task ends with a value, with its own error, or cancelled. Tell the three apart, stop the rest on the first error, and report which task did what.",
    "rule": "On the first task error, call `abort_all()` and keep draining: dropping the set also aborts, but only draining reports each cancellation.",
    "explanation": [
        "A task that returns `Result<T, E>` gives `join_next` an `Option<Result<Result<T, E>, JoinError>>`: two layers that mean different things. The outer `Err(JoinError)` means the task never finished its body: it was cancelled, or (on a desktop) it panicked. The inner `Err(E)` means the task ran to the end and reported its own, expected failure. Handle them separately: your error type describes what went wrong in the work; `JoinError` describes what happened to the task.",
        "Fail fast. When several fetches run in parallel and the result is useless without all of them, the first error should stop the rest instead of letting them finish work nobody will use. `set.abort_all()` marks every task still in the set. Each one is dropped the next time it would be polled, at its current `.await`; code between two awaits still completes. Keep calling `join_next` afterwards: every aborted task arrives as an `Err(JoinError)` whose `is_cancelled()` is true, and a task that finished just before the abort still delivers its value. Returning early instead drops the set, which aborts the tasks too, so nothing leaks, but you never learn which ones were cancelled. `shutdown().await` aborts and waits without reporting anything.",
        "Results arrive in completion order, so you need to know which task each one belongs to. `JoinSet::spawn` returns an `AbortHandle`, and `handle.id()` is the task's `tokio::task::Id`, unique among the tasks that are alive. Keep a map from `Id` to a name. `join_next_with_id` returns `(Id, value)` for a finished task, and `JoinError::id()` identifies a cancelled or panicked one. Inside a task, `tokio::task::id()` returns its own id.",
        "An `AbortHandle` cancels one task without owning its result. `JoinHandle::abort_handle()` gives you one for a plain spawned task, so a supervisor can cancel a superseded search while another part of the program still awaits the `JoinHandle`. Aborting is a request: a task that already completed keeps its value, and `AbortHandle::is_finished()` tells you whether it has ended. Aborting a `JoinSet` task through its handle makes `join_next` report a cancelled `JoinError` for it.",
        "On the device a panic aborts the whole program, so `is_panic()` never appears; failures you expect must be `Err` values returned by the task. On a desktop, re-raise a panic you did not expect with `std::panic::resume_unwind(error.into_panic())`, as the lab's last match arm does.",
        "The lab fetches five shards with different numbers of scheduler turns: `users` 1, `billing` 2 (it fails), `orders` 4, `search` 6 and `audit` 8. Implement `gather`. On the current-thread scheduler `users` finishes first and `billing` fails next, so a correct `gather` reports one value, the `billing` error, and the other three as cancelled. The `finished` counter proves the aborted fetches never ran to the end.",
        "Terminal practice: `cargo test -- --list` lists the three tests; `cargo test first_error` runs only the fail-fast test. `grep -n \"abort\" src/main.rs` shows every place a task can be cancelled.",
    ],
    "example": """use std::collections::HashMap;
use tokio::runtime::Builder;
use tokio::task::{JoinSet, yield_now};

fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let mut set = JoinSet::new();
        let mut names = HashMap::new();
        for (name, turns, ok) in [("a", 0, true), ("b", 1, false), ("c", 5, true)] {
            let handle = set.spawn(async move {
                for _ in 0..turns {
                    yield_now().await;
                }
                if ok { Ok(turns) } else { Err("refused") }
            });
            names.insert(handle.id(), name);
        }
        while let Some(joined) = set.join_next_with_id().await {
            match joined {
                Ok((id, Ok(value))) => println!("{} finished: {value}", names[&id]),
                Ok((id, Err(error))) => {
                    println!("{} failed: {error}; aborting the rest", names[&id]);
                    set.abort_all();
                }
                Err(e) if e.is_cancelled() => println!("{} cancelled", names[&e.id()]),
                Err(e) => std::panic::resume_unwind(e.into_panic()),
            }
        }
    });
}
""",
    "example_caption": "Three tasks: one value, one error that triggers `abort_all`, and one cancellation reported by name through its task `Id`.",
    "practice": """let mut set = JoinSet::new();
for shard in shards {
    set.spawn(fetch(shard));
}
while let Some(joined) = set.join_next().await {
    let page = joined??; // what does each `?` unwrap?
    merge(page);
}
// After an early return, what happens
// to the fetches still running?""",
    "task": "Implement `gather`: drain with `join_next_with_id`, keep each value with its shard name, record the first error and call `abort_all()`, and report every cancellation by name. Run until it prints `tokio-joinset-failures: ok`, then run `cargo test`.",
    "success": "Run prints `users` 10, the `billing` error, `audit`, `orders` and `search` as cancelled, `finished 2`, and `tokio-joinset-failures: ok`; all three tests pass.",
    "question": "A `JoinSet<Result<u32, MyError>>` yields `Some(Ok(Err(e)))`. What happened to that task?",
    "answers": [
        "It was cancelled before it finished",
        "It panicked",
        "It ran to the end and returned its own error `e`",
        "The set is empty",
    ],
    "correct": 2,
    "feedback": "The outer `Ok` means the task finished its body; the inner `Err(e)` is the value it returned. Cancellations and panics arrive as the outer `Err(JoinError)`.",
    "recall": [
        {"question": "After `abort_all()`, why keep calling `join_next` instead of returning?",
         "answer": "Each aborted task then reports an `Err(JoinError)` whose `is_cancelled()` is true, and a task that finished just before the abort still delivers its value. Returning early drops the set, which aborts the tasks as well, but nothing tells you which were cancelled."},
        {"question": "How do you find out which task a `JoinError` belongs to?",
         "answer": "Keep the `Id` of the `AbortHandle` that `spawn` returns, mapped to a name. `JoinError::id()` gives the cancelled or panicked task's id, and `join_next_with_id` gives the id of each finished task.",
         "code": "let handle = set.spawn(fetch(shard));\nnames.insert(handle.id(), shard.name);\n// later, in the drain loop:\nErr(e) => println!(\"{} failed\", names[&e.id()]),"},
    ],
    "misconception": "`abort_all()` stops every task at once, so their outcomes no longer matter.",
    "correction": "Abort is a request applied at each task's next poll. A task that already finished keeps its value, and every cancelled one reports a `JoinError` that you should drain and count.",
    "trace": [
        ("Spawn", "Five fetches start; `names` maps each `AbortHandle` id to its shard name."),
        ("First value", "`users` needs one extra turn and finishes first, so `values` gets `users` with 10."),
        ("First error", "`billing` returns `Err(Unavailable)` on its third poll; `gather` records it and calls `abort_all()`."),
        ("Drain", "`orders`, `search` and `audit` are dropped at their next poll and arrive as cancelled `JoinError`s; only two fetches finished."),
    ],
    "transfer": "Write a best-effort variant: keep every successful value, collect all errors instead of aborting, and return both. Name one caller that wants fail-fast and one that wants best effort.",
}

LESSONS = [WHY_TOKIO, RUNTIME_BLOCK_ON, TASK_HANDLES, JOINSET_FAILURES]
