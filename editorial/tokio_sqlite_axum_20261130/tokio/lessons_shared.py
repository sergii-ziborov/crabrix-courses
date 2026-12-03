"""Unit 4: locks across awaits, readers and writers, wake-ups, and one-time initialization."""

MUTEX_ACROSS_AWAIT = {
    "id": "tokio-mutex-across-await",
    "lab": True,
    "title": "Which Mutex? Holding a Lock Across .await",
    "concept": "Lost updates at await points, a tokio::sync::Mutex guard across .await, and std::sync::Mutex for short sections",
    "minutes": 22,
    "summary": "Even on one thread, a read-modify-write that awaits in the middle can lose updates. Hold a Tokio mutex across that await, or keep the critical section free of awaits and use the standard mutex.",
    "rule": "Use `std::sync::Mutex` when the critical section has no `.await`; when it must span one, hold a `tokio::sync::Mutex` guard across it.",
    "explanation": [
        "Tasks interleave at every `.await`, so a race does not need threads. The lab's `deposit_racy` locks the ledger, reads the balance, releases the lock, awaits an audit, then locks again and writes the old balance plus the amount. Five deposits on a current-thread runtime all read 0 before any of them writes, the last write wins, and the balance ends at 10 instead of 50. There is no data race in Rust's sense and no error: every lock was used correctly, but the invariant (read, check, write as one step) spanned an `.await`. The compiler cannot see that.",
        "`tokio::sync::Mutex` is built for that case. `lock().await` waits without blocking the thread, the guard is `Send` and may be held across `.await`, and waiting tasks acquire the lock in the exact order they called `lock` (Tokio documents it as FIFO). `lock_owned()` on an `Arc<Mutex<T>>` returns an `OwnedMutexGuard` that can move into a spawned task, and `try_lock()` returns `Err` at once when the lock is held. Holding one guard across the audit turns read, await and write into one critical section: the other deposits wait in `lock()`, the balance reaches 50, and the history shows arrival order.",
        "Tokio's own documentation says the standard library's mutex is \"ok and often preferred\" in async code: it is cheaper, and the async mutex is only needed when the lock must stay held across an `.await`. If the value is just data, lock, update or copy, and let the guard drop before the next await. The compiler helps here: `std::sync::MutexGuard` is not `Send`, so `tokio::spawn` rejects a task that keeps one across an `.await` with \"future cannot be sent between threads safely\". Where nothing forces `Send` (inside `block_on`, or on a `LocalSet`), Tokio's documentation warns that holding a std guard across an await \"can easily lead to deadlocks\": on a current-thread runtime, a second task that locks it blocks the only thread, and the standard library says a second lock from the thread that holds it never returns.",
        "Holding the async mutex has a cost: everybody who needs the lock now waits for the whole await, so a slow audit serializes all deposits. Two alternatives avoid long holds. Compute outside the lock, then take it briefly to check that the balance you read is unchanged and write, retrying on a conflict. Or give the state to one task that owns it and serves requests over a channel, the actor pattern of the oneshot lesson later in this course; Tokio's documentation suggests exactly that for shared I/O resources. Keep the async mutex for short awaits that really must be inside the section, such as one request on a shared connection.",
        "In the lab, `deposit_racy` is given so you can see the bug: `main` first asserts that it loses four deposits. Implement `deposit` with the Tokio guard held across `audit`. `Calls` counts deposits with a standard mutex and no await inside: the right tool for that part.",
        "Terminal practice: `cargo run` prints the racy and the fixed balance; `cargo test held_guard` runs the test that checks arrival order. Then, in `deposit`, try a `std::sync::Mutex` guard held across `audit` and read the compiler error at `set.spawn`; undo it. `grep -n \"lock()\" src/main.rs` lists every lock.",
    ],
    "example": """use std::sync::Arc;
use tokio::runtime::Builder;
use tokio::sync::Mutex;
use tokio::task::{JoinSet, yield_now};

fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let hits = Arc::new(std::sync::Mutex::new(0u32)); // no await inside
        let seats = Arc::new(Mutex::new(Vec::new())); // held across an await
        let mut set = JoinSet::new();
        for guest in ["ana", "bo", "cy"] {
            let (hits, seats) = (hits.clone(), seats.clone());
            set.spawn(async move {
                *hits.lock().unwrap() += 1; // guard dropped at the semicolon
                let mut taken = seats.lock().await;
                let seat = taken.len() + 1;
                yield_now().await; // confirm with a payment service
                taken.push((guest, seat));
            });
        }
        while let Some(done) = set.join_next().await {
            done.unwrap();
        }
        println!("hits {}", hits.lock().unwrap());
        println!("seats {:?}", seats.lock().await);
    });
}
""",
    "example_caption": "A standard mutex counts hits with no await inside; a Tokio mutex keeps pick, confirm and record together, so no two guests get the same seat.",
    "practice": """let balance = ledger.lock().await.balance;
let approved = audit(balance, amount).await;
ledger.lock().await.balance = approved;""",
    "task": "Implement `deposit`: record the call, then hold one `tokio::sync::Mutex` guard while you read the balance, await `audit`, and write the approved balance and the deposit id. Run until it prints `tokio-mutex-across-await: ok`, then run `cargo test`.",
    "success": "Run prints `racy: balance 10`, then `yours: balance 50, history [1, 2, 3, 4, 5]` and `tokio-mutex-across-await: ok balance=50`; all three tests pass.",
    "question": "Five tasks on a current-thread runtime each run the practice code with `amount` 10, starting from a balance of 0. What is the final balance?",
    "answers": [
        "50: with one thread, nothing can interleave",
        "10: every task reads 0 before any of them writes, so four deposits are lost",
        "It does not compile",
        "It deadlocks",
    ],
    "correct": 1,
    "feedback": "Tasks interleave at every `.await`. Each lock was released before the audit, so all five read the same balance. Hold one guard across the audit, or restructure so the write checks what it read.",
    "recall": [
        {"question": "When is `std::sync::Mutex` the right choice inside async code?",
         "answer": "When the critical section is short and has no `.await`: lock, update or copy, and let the guard drop before the next await. It is cheaper than Tokio's mutex, and Tokio's documentation prefers it for plain data."},
        {"question": "Why does `tokio::spawn` reject a task that holds a `std::sync::MutexGuard` across an `.await`?",
         "answer": "The standard guard is not `Send`, so a future that keeps it across an await is not `Send`, and `tokio::spawn` requires `Send` futures. Drop the guard before awaiting, or use `tokio::sync::Mutex`, whose guard is `Send`.",
         "code": "let n = { *counter.lock().unwrap() }; // guard dropped here\npublish(n).await;"},
    ],
    "misconception": "On a single-thread runtime there are no races, so locks only matter with threads.",
    "correction": "Tasks interleave at every `.await`. A read-modify-write that awaits in the middle loses updates on one thread just as it would on many.",
    "trace": [
        ("Racy reads", "Each `deposit_racy` locks, reads 0 and releases before awaiting `audit`, so all five tasks hold the same stale balance."),
        ("Last write wins", "Each one writes 0 plus 10; the final balance is 10 and four deposits are gone."),
        ("Held guard", "In `deposit`, task 1 keeps the guard across `audit`; tasks 2 to 5 wait in `lock()` in arrival order."),
        ("Result", "Each deposit sees the previous balance: 10, 20, 30, 40, 50, with history `[1, 2, 3, 4, 5]`."),
    ],
    "transfer": "Make the audit take ten turns and count how long deposit 5 waits. Then redesign `deposit` so the audit runs without the lock and the write checks that the balance is unchanged, retrying otherwise. Compare both designs under five concurrent deposits.",
}

RWLOCK_CONFIG = {
    "id": "tokio-rwlock-config",
    "lab": True,
    "title": "Many Readers, One Writer: RwLock",
    "concept": "Read and write guards, updates nobody sees half of, and Tokio's fair, write-preferring queue",
    "minutes": 20,
    "summary": "Readers can share an `RwLock`; a writer holds it alone. Make each update one write section, and expect late readers to queue behind a waiting writer.",
    "rule": "Make every update one write section: readers then see the old value or the new one, never a mix of both.",
    "explanation": [
        "`tokio::sync::RwLock<T>` gives out any number of read guards at once, or one write guard alone. It suits data that is read often and changed rarely: configuration, routing tables, feature flags, a cache refreshed now and then. `read().await` returns a guard that derefs to `&T`, `write().await` one that derefs to `&mut T`; both may be held across `.await`. `try_read` and `try_write` never wait, and `read_owned` and `write_owned` on an `Arc<RwLock<T>>` return guards that can move into a task.",
        "An invariant that spans fields must change in one write section. In the lab a config is valid only when `limit` equals `version` times 100. A writer that sets `version`, drops its guard, awaits the validation and then takes the lock again to set `limit` opens a gap: a reader that gets the lock in between sees version 2 with limit 100, and has no way to notice. Either hold the write guard across the validation, or validate first without any lock and then take the write guard only to assign both fields. The second keeps the write section short; both are correct.",
        "Tokio's `RwLock` is fair, which its documentation also calls write-preferring: lock requests are served first in, first out, and a read lock is not given out while a write request queued before it is still waiting. That prevents a steady stream of readers from starving a writer. The standard library's `RwLock` leaves the policy to the operating system. The consequence is easy to miss: a long-held read guard delays not only the writer but every reader that arrives after the writer.",
        "An `RwLock` is not always the best tool. When reads are short, a `Mutex` is often just as fast and simpler, because an `RwLock` does more bookkeeping. When readers only need a snapshot of the latest value, a `watch` channel, or an `Arc<Config>` swapped under a brief lock, lets each reader keep its snapshot without holding any lock. The lab holds read guards for a whole request on purpose: that guarantees one consistent config per request, at the price of delaying updates.",
        "The lab runs two long requests (eight turns each) holding read guards. The operator's update to version 2 arrives one turn later and must wait; a late request arrives four turns after that, while the writer is still waiting. Implement `apply_update`. The assertions require that no reader ever sees a half-applied config, that the two early readers overlapped (peak 2), that they saw version 1, and that the late reader saw version 2.",
        "Terminal practice: `cargo run` prints what each reader saw; `cargo test update` runs the test that an update is complete when it returns. Change `read()` to `write()` in `handle_request`, run, and see which assertion fails; restore it.",
    ],
    "example": """use std::sync::Arc;
use tokio::runtime::Builder;
use tokio::sync::RwLock;
use tokio::task::yield_now;

fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let routes = Arc::new(RwLock::new(vec!["/a"]));
        let reader = routes.clone();
        let request = tokio::spawn(async move {
            let table = reader.read().await;
            for _ in 0..3 {
                yield_now().await; // serve a request with this table
            }
            table.len()
        });
        yield_now().await; // the request now holds its read guard
        let shared = routes.try_read().is_ok(); // readers share
        let blocked = routes.try_write().is_err(); // a writer must wait
        routes.write().await.push("/b"); // waits for the request
        println!("request saw {} route(s)", request.await.unwrap());
        println!("second reader allowed: {shared}, writer blocked: {blocked}");
        println!("now {:?}", routes.read().await);
    });
}
""",
    "example_caption": "While a request holds a read guard, another reader is allowed and a writer must wait; the push lands as one change after the request.",
    "practice": """// The operator updates two related fields.
config.write().await.version = 2;
let limit = validate(2).await;
config.write().await.limit = limit;
// What can a reader see between
// the two writes?""",
    "task": "Implement `apply_update` so that readers never see `version` and `limit` from different updates. Run until it prints `tokio-rwlock-config: ok`, then run `cargo test`.",
    "success": "Run prints that both early readers saw version 1, the late reader saw version 2 with limit 200, peak readers 2, and `tokio-rwlock-config: ok`; both tests pass.",
    "question": "Two tasks hold read guards, a writer waits in `write().await`, and a third task calls `read().await`. What happens with Tokio's `RwLock`?",
    "answers": [
        "The third reader joins the first two at once",
        "The writer's request is cancelled",
        "Both the writer and the third reader proceed together",
        "The third reader waits behind the writer, because requests are served in arrival order",
    ],
    "correct": 3,
    "feedback": "Tokio's `RwLock` is fair: a read lock is not handed out while an earlier write request is waiting, so readers cannot starve a writer.",
    "recall": [
        {"question": "How can an `RwLock` update show readers half a change, even though every access takes a guard?",
         "answer": "When the writer splits the update into two write sections with an `.await` between them, a reader can take the lock in the gap and see new and old fields together. Do the whole update under one write guard."},
        {"question": "When is an `RwLock` a poor choice compared with a `Mutex` or a `watch` channel?",
         "answer": "When reads are short, a `Mutex` is usually as fast and simpler. When readers only need the latest snapshot, a `watch` channel or an `Arc` swapped under a brief lock lets them keep it without holding any lock."},
    ],
    "misconception": "An `RwLock` always lets a new reader in while other readers hold it.",
    "correction": "Tokio's `RwLock` is fair: once a writer is waiting, later readers queue behind it, so a long read guard delays everyone who arrives after the writer.",
    "trace": [
        ("Shared reads", "Two requests take read guards and hold them for eight turns; the reader gauge reaches 2."),
        ("Writer waits", "`apply_update` asks for the write lock and must wait until both read guards are dropped."),
        ("Late reader queues", "A third request arrives and is queued behind the writer instead of joining the readers."),
        ("One change", "The writer sets version 2 and limit 200 together, and the late reader sees exactly that."),
    ],
    "transfer": "Replace the `RwLock<Config>` with a `watch` channel and let each request take `borrow().clone()` when it starts. Which assertions change meaning, and what does a request see while an update is in progress?",
}

NOTIFY_WAKEUPS = {
    "id": "tokio-notify-wakeups",
    "lab": True,
    "title": "Wake a Worker with Notify, Without Losing the Signal",
    "concept": "notify_one permits, notify_waiters, check-then-wait loops and a closed flag",
    "minutes": 20,
    "summary": "`Notify` carries no data, only \"something changed, look again\". Check the shared state first, wait only when there is nothing to do, and check again after every wake-up.",
    "rule": "Check the state before waiting and after every wake-up; `notify_one` stores one permit, so a signal sent before the wait is not lost.",
    "explanation": [
        "`tokio::sync::Notify` is the smallest coordination primitive: tasks wait in `notified().await`, and others call `notify_one()` or `notify_waiters()`. It carries no value. Use it when the information lives somewhere else (a queue behind a standard mutex, an atomic flag, a cache) and the waiting task only needs to know that it should look again. When a channel can carry the data itself, an `mpsc` queue is usually simpler.",
        "The two methods behave differently when nobody is waiting. `notify_one` wakes one waiting task; if none is waiting it stores a permit, and the next `notified().await` completes at once. Tokio's documentation describes it as a semaphore that holds at most one permit: three calls with nobody waiting still leave one permit. `notify_waiters` wakes every task that is already waiting and stores nothing, so a task that starts waiting afterwards sleeps until the next notification.",
        "Therefore the waiting side must be a loop: look at the state; take work if there is some; finish if the source is closed; otherwise wait, and after waking, look again. Waiting first and looking afterwards breaks: one stored permit stands for three jobs, so the worker takes one job per wake-up and then sleeps with two jobs queued. Looking once without ever waiting ends the worker the first time the queue is momentarily empty. And look at the queue before the closed flag, or jobs submitted just before `close` are dropped.",
        "On a multi-thread runtime there is a gap between checking the state and starting to wait, and a `notify_waiters` that lands in the gap is lost. `notify_one` is safe because it leaves a permit. When you need to wake many waiters, create the `Notified` future, pin it, call `enable()` on it to register without waiting, then check the state, and only then await it; Tokio's documentation shows this pattern. On the device's current-thread runtime nothing runs between your check and your await, but code meant for a server should close the gap anyway.",
        "The lab's `Jobs` combines a `std::sync::Mutex<VecDeque<u32>>` (never held across an await), an `AtomicBool` closed flag and a `Notify`. Three jobs are submitted before the worker exists, which leaves one permit for three jobs; more arrive while the worker waits, and finally `close` is called. Implement `submit` and `next_job`. A watchdog reports a worker that sleeps while jobs are still queued.",
        "Terminal practice: `cargo test close_drains` runs the test that submits two jobs and closes before the worker starts. Then move `self.wake.notified().await` to the top of the loop in `next_job`, run, read the watchdog message, and restore it.",
    ],
    "example": """use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::Poll;
use tokio::runtime::Builder;
use tokio::sync::Notify;

fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let notify = Notify::new();
        notify.notify_one(); // nobody waits: one permit is stored
        notify.notify_one(); // permits do not add up
        notify.notified().await; // completes at once, using the permit
        let mut second = pin!(notify.notified());
        let ready = poll_fn(|cx| Poll::Ready(second.as_mut().poll(cx).is_ready())).await;
        println!("second wait ready at once: {ready}");
        notify.notify_waiters(); // wakes the waiter registered above
        second.await;
        println!("woken by notify_waiters");
        notify.notify_waiters(); // nobody waits now: nothing is stored
        let mut late = pin!(notify.notified());
        let ready = poll_fn(|cx| Poll::Ready(late.as_mut().poll(cx).is_ready())).await;
        println!("late wait ready at once: {ready}");
    });
}
""",
    "example_caption": "Two `notify_one` calls leave one permit; `notify_waiters` wakes a registered waiter but stores nothing for a later one.",
    "practice": """async fn next_job(&self) -> Option<u32> {
    loop {
        self.wake.notified().await;
        if let Some(job) = self.pop() {
            return Some(job);
        }
        if self.is_closed() {
            return None;
        }
    }
}""",
    "task": "Implement `submit` (push, then wake with the method that keeps a permit) and `next_job` (check the queue, then the closed flag, then wait, in a loop). Run until it prints `tokio-notify-wakeups: ok`, then run `cargo test`.",
    "success": "Run prints `worker processed [1, 2, 3, 4, 5, 6]` and `tokio-notify-wakeups: ok processed=6`; all three tests pass.",
    "question": "Three jobs are pushed and `notify_one` is called three times while the worker is busy. How many permits are stored?",
    "answers": [
        "None: a notification is lost when nobody waits",
        "Three, one per call",
        "One: permits do not add up, so the worker must check the queue again after each wake-up",
    ],
    "correct": 2,
    "feedback": "`notify_one` stores at most one permit. A loop that checks the queue after waking takes all three jobs; a loop that waits before every job takes one and sleeps.",
    "recall": [
        {"question": "What is the difference between `notify_one` and `notify_waiters` when nobody is waiting?",
         "answer": "`notify_one` stores one permit, so the next `notified().await` returns at once. `notify_waiters` stores nothing: it wakes only tasks already waiting, and a task that starts waiting later sleeps until the next notification."},
        {"question": "Why must the waiting side of a `Notify` be a check-then-wait loop?",
         "answer": "A wake-up only says \"look again\". One permit may stand for several changes, or the change may already be handled. Checking before waiting and after every wake-up takes all pending work and never sleeps while work is queued.",
         "code": "loop {\n    if let Some(job) = queue.lock().unwrap().pop_front() {\n        return Some(job);\n    }\n    notify.notified().await;\n}"},
    ],
    "misconception": "Every `notify_one` call earns one more wake-up, so the worker can take one job per notification.",
    "correction": "Permits do not accumulate. One stored permit can stand for many jobs, so the worker must drain the queue after each wake-up.",
    "trace": [
        ("Burst", "Jobs 1 to 3 are pushed before the worker exists; three `notify_one` calls leave a single permit."),
        ("Drain", "The worker checks the queue first and takes 1, 2 and 3 without waiting."),
        ("Idle", "The queue is empty and not closed, so the worker waits; `submit(4)` wakes it."),
        ("Close", "Jobs 5 and 6 and `close` arrive together; the worker takes both before it sees the flag and returns `None`."),
    ],
    "transfer": "Add a second worker that shares `Jobs`. Decide whether `close` should call `notify_one` or `notify_waiters`, and explain what happens to a worker that is busy with a job at the moment `close` runs.",
}

ONCE_CELL_INIT = {
    "id": "tokio-once-cell-init",
    "lab": True,
    "title": "Initialize Once for Many Callers: OnceCell",
    "concept": "get_or_try_init, one initializer at a time, failures that are not cached, and the stampede it prevents",
    "minutes": 18,
    "summary": "When many tasks need something expensive that does not exist yet, let exactly one create it while the others wait. A failure goes to its caller, and the next caller tries again.",
    "rule": "Initialize shared state with `OnceCell::get_or_try_init`: one attempt runs at a time, `Ok` is kept for everyone, and `Err` is never cached.",
    "explanation": [
        "Services create some things on first use: a database pool, an HTTP client with loaded certificates, a parsed settings file. When the first requests arrive together, each one sees \"not created yet\" and starts creating it: a stampede. You open five connections and throw four away, and if the dependency is failing, it receives five attempts at once instead of one.",
        "`tokio::sync::OnceCell<T>` is a cell that is set at most once, by an async initializer. `get_or_init(|| async { ... }).await` returns `&T`: at once if the cell is set; otherwise the first caller runs the initializer while later callers wait for it, and all of them receive the same value. `get_or_try_init` takes an initializer that returns `Result<T, E>`. On `Ok` the value is stored for everybody. On `Err` the error goes to the caller whose attempt failed, nothing is stored, and one of the waiting callers starts another attempt. `get()` reads without waiting, `set()` stores a value if the cell is empty, and `initialized()` tells you whether it is set.",
        "Cancellation is handled the same way. Tokio documents that if the initializer returns an error, is cancelled or panics, the attempt is abandoned and a waiting caller starts a new one. So a request that is dropped while it is connecting does not leave the cell half-initialized or the other requests waiting forever.",
        "Compare the alternatives. `std::sync::OnceLock` and `LazyLock` do the same for synchronous initialization and block other threads while one initializes, so they cannot await a connection. Check-then-set (`if cell.get().is_none() { connect, then set }`) is the stampede: the cell ends up correct, but every concurrent caller connected. A `Mutex<Option<T>>` held across the initialization also works, but every later read still takes the lock; reading an initialized `OnceCell` takes none.",
        "In the lab five request tasks need the client at once. The connector takes three turns per attempt and refuses the first one. Implement `client`. A correct solution makes exactly two attempts: request 0 receives `Err(Refused)` because it ran the failed attempt, and requests 1 to 4 share the client from attempt 2. A check-then-set version makes five attempts and hands out four different clients.",
        "Terminal practice: `cargo run` prints every request's result and the number of attempts; `cargo test not_cached` runs the test with two callers and one refused attempt. `grep -n \"get_or\" src/main.rs` shows where initialization happens.",
    ],
    "example": """use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use tokio::runtime::Builder;
use tokio::sync::OnceCell;
use tokio::task::{JoinSet, yield_now};

fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let settings: Arc<OnceCell<String>> = Arc::new(OnceCell::new());
        let loads = Arc::new(AtomicU32::new(0));
        let mut set = JoinSet::new();
        for _ in 0..4 {
            let (settings, loads) = (settings.clone(), loads.clone());
            set.spawn(async move {
                let value = settings
                    .get_or_init(|| async {
                        loads.fetch_add(1, Ordering::SeqCst);
                        yield_now().await; // slow: read a file, connect
                        "settings v1".to_string()
                    })
                    .await;
                value.len()
            });
        }
        while let Some(done) = set.join_next().await {
            assert_eq!(done.unwrap(), 11);
        }
        println!("4 callers, {} load(s)", loads.load(Ordering::SeqCst));
    });
}
""",
    "example_caption": "Four tasks ask for the settings at once; one runs the slow load while the others wait, and all four read the same value.",
    "practice": """async fn client(cell: &OnceCell<Client>) -> Client {
    if let Some(client) = cell.get() {
        return client.clone();
    }
    let client = connect().await;
    let _ = cell.set(client.clone());
    client
}""",
    "task": "Implement `client` with `OnceCell::get_or_try_init` so that concurrent callers wait for one attempt, a failed attempt reaches its caller and is not stored, and the next caller retries. Run until it prints `tokio-once-cell-init: ok`, then run `cargo test`.",
    "success": "Run prints `Err(Refused)` for request 0, generation 2 for the other four, `connect attempts: 2` and `tokio-once-cell-init: ok attempts=2`; all three tests pass.",
    "question": "Five tasks call the practice `client` at the same time while the cell is empty. How many connections are opened?",
    "answers": [
        "One: `set` makes the other tasks wait",
        "Five: each task sees an empty cell before any connection finishes, and `set` keeps only the first",
        "None: `set` fails on a current-thread runtime",
        "One per thread, so one on the device",
    ],
    "correct": 1,
    "feedback": "`get` and `set` are two separate steps with an await between them. `get_or_init` and `get_or_try_init` make the other callers wait for the running attempt instead of starting their own.",
    "recall": [
        {"question": "With `get_or_try_init`, what happens to an `Err` from the initializer, and to the callers waiting behind it?",
         "answer": "The `Err` goes to the caller whose attempt failed and is not stored. The cell stays empty, and one of the waiting callers runs the initializer again; once an attempt succeeds, every later caller gets that value."},
        {"question": "Why not use `std::sync::OnceLock` to create a Tokio client lazily?",
         "answer": "`OnceLock` initializes synchronously and blocks other threads until the closure returns, so its initializer cannot await a connection. Tokio's `OnceCell` waits asynchronously, and its initializer is an async block."},
    ],
    "misconception": "Checking `cell.get()` before connecting is enough to create a shared resource only once.",
    "correction": "Between the check and the `set`, other tasks run and make the same check. Only `get_or_init` and `get_or_try_init` let one attempt run while the rest wait.",
    "trace": [
        ("First caller", "Request 0 finds the cell empty and runs `connect`; requests 1 to 4 wait for that attempt."),
        ("Refused", "Attempt 1 fails after three turns; request 0 receives `Err(Refused)` and nothing is stored."),
        ("Retry", "Request 1 runs the initializer again; attempt 2 returns generation 2 and the cell keeps it."),
        ("Shared", "Requests 2 to 4 read the stored client: two attempts for five callers."),
    ],
    "transfer": "A stored client can break later. Design a replacement: which requests keep the old client, which wait for the new one, and how you prevent five requests from replacing it at the same time. Name the primitive from this unit that you would combine with `OnceCell`.",
}

LESSONS = [MUTEX_ACROSS_AWAIT, RWLOCK_CONFIG, NOTIFY_WAKEUPS, ONCE_CELL_INIT]
