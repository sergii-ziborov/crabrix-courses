"""Unit 1: the runtime you build yourself, and the tasks you own."""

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
        "This course is built around one practical problem: a producer that is faster than its consumer. Every lesson adds the primitive that problem needs next, and the final lab combines them. It starts here, because every later behaviour (where the producer waits, when the worker sees a stop signal) follows from how the scheduler hands out turns.",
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

LESSONS = [RUNTIME_BLOCK_ON, TASK_HANDLES]
