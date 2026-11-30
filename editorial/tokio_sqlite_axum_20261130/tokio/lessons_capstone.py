"""Unit 4: reply channels, stuck tasks, the desktop runtime and the final lab."""

ONESHOT_REPLY = {
    "id": "tokio-oneshot-reply",
    "lab": True,
    "title": "Request and Response with oneshot",
    "concept": "An actor task, a reply channel per request, and the three ways a call can fail",
    "minutes": 20,
    "summary": "Put a `oneshot::Sender` inside each request: one task owns the state, and every caller gets exactly one answer or a clear error.",
    "rule": "A reply channel can fail on either side: the caller maps a missing reply to an error, and the actor ignores a reply nobody is waiting for.",
    "explanation": [
        "An `mpsc` queue carries requests in one direction. To get an answer back, put a `oneshot::Sender` in the request: the worker replies exactly once, and the caller awaits the matching `oneshot::Receiver`. This is the actor pattern. One task owns the state (a counter, a connection, a cache), other tasks talk to it only through messages, no `Mutex` is needed, and the bounded request queue gives backpressure on callers.",
        "`oneshot::channel()` returns a `Sender` and a `Receiver`. `Sender::send(value)` is synchronous and consumes the sender; it returns `Err(value)` when the receiver has been dropped. The `Receiver` is itself a future: it yields `Ok(value)`, or `Err(RecvError)` when the sender was dropped without sending (the actor exited, or forgot to answer). `Sender::is_closed()` and `closed().await` let a worker skip work whose caller has already gone, and `Receiver::try_recv()` checks without waiting.",
        "A call can fail in three places, and each needs its own handling. The request is not delivered: the request `send` returns `Err` because the actor has stopped. The reply never comes: the `oneshot` receiver returns `RecvError`. The caller gave up: the actor's `reply.send` returns `Err`. The last one is not the actor's failure. Ignore it (`let _ = reply.send(total);`) or log it, and keep serving. An `.unwrap()` there turns one impatient caller into a crashed actor, and on the device a panic ends the whole program.",
        "On a desktop, `tokio::time::timeout(duration, response)` is the usual way a caller gives up: at the deadline the receiver is dropped and the actor sees its reply fail. The device profile has no timers, so bound waiting by design: a bounded request queue and an actor that always replies or drops the sender.",
        "A `oneshot` is also the right tool for any single event: \"ready\", \"done\", \"shutdown complete\". The final lab uses one as a milestone: the worker tells `main` exactly once that it has processed enough items, and `main` then sends the stop signal.",
        "Implement `counter_actor`: receive commands until `recv` returns `None`; for `Add` update the total and reply with it; for `Get` reply with the total; ignore failed replies; return the final total. The scenario includes a caller that drops its receiver before the answer arrives.",
        "Terminal practice: `cargo test abandoned` runs the test with the impatient caller; `grep -n \"oneshot\" src/main.rs` shows every place a reply channel is created or used.",
    ],
    "example": """use tokio::runtime::Builder;
use tokio::sync::{mpsc, oneshot};

struct Ask {
    question: String,
    reply: oneshot::Sender<usize>,
}

fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let (tx, mut rx) = mpsc::channel::<Ask>(8);
        let server = tokio::spawn(async move {
            while let Some(ask) = rx.recv().await {
                // The caller may have given up: ignore a failed reply.
                let _ = ask.reply.send(ask.question.len());
            }
        });
        let (reply, answer) = oneshot::channel();
        let question = "how long?".to_string();
        tx.send(Ask { question, reply }).await.unwrap();
        println!("answer: {}", answer.await.unwrap());
        drop(tx);
        server.await.unwrap();
    });
}
""",
    "example_caption": "The request carries its own `oneshot::Sender`; the server answers once and ignores a caller that has gone.",
    "practice": """while let Some(command) = commands.recv().await {
    match command {
        Command::Add { amount, reply } => {
            total += amount;
            reply.send(total).unwrap();
        }
        Command::Get { reply } => {
            reply.send(total).unwrap();
        }
    }
}""",
    "task": "Implement `counter_actor`: serve `Add` and `Get` until every sender is gone, reply on each `oneshot`, ignore a reply whose receiver was dropped, and return the final total. Run until it prints `tokio-oneshot-reply: ok`, then run `cargo test`.",
    "success": "Run prints `replies [5, 15, 35, 135]`, final total 135, `late call Err(ActorStopped)` and `tokio-oneshot-reply: ok`.",
    "question": "The caller timed out and dropped its `oneshot::Receiver`. What does the actor's `reply.send(total)` return, and what should the actor do?",
    "answers": [
        "`Ok(())`; the value waits until a new receiver appears",
        "`Err(total)`: the value comes back, and the actor should ignore it and keep serving",
        "It waits until the caller reconnects",
        "It panics inside Tokio",
    ],
    "correct": 1,
    "feedback": "`oneshot::Sender::send` returns the value when nobody is listening. That is the caller's decision, not an actor failure, so the actor discards it and continues.",
    "recall": [
        {"question": "What does awaiting a `oneshot::Receiver` return when the sender is dropped without sending?",
         "answer": "`Err(RecvError)`. The caller learns that no reply will ever come (the actor exited or skipped the answer) instead of waiting forever."},
        {"question": "Why should an actor not call `.unwrap()` on `reply.send(value)`?",
         "answer": "`send` fails when the caller dropped its receiver, for example after a timeout. Unwrapping turns one impatient caller into a dead actor for everyone, and on the device the panic ends the whole program. Ignore or log the error instead."},
    ],
    "misconception": "If the reply cannot be delivered, the actor has failed and should stop.",
    "correction": "A dropped receiver means the caller stopped waiting. The actor discards that reply and keeps serving the other callers.",
    "trace": [
        ("Request", "`add` creates a `oneshot` pair, sends `Add` with the sender, and awaits the receiver."),
        ("Serve", "The actor updates its total and answers on the `oneshot`: 5, then 15, then 35."),
        ("Abandoned", "The caller of `Add { amount: 100 }` drops its receiver; the actor's send fails and is ignored."),
        ("Stop", "All senders are gone, `recv` returns `None`, and the actor returns 135."),
    ],
    "transfer": "Add a `Reset { reply }` command that returns the old total. Then make the actor check `reply.is_closed()` before doing expensive work, and name the case where that saves something.",
}

STUCK_TASK_DEBUGGING = {
    "id": "tokio-stuck-task-debugging",
    "lab": True,
    "title": "Finding a Stuck Task",
    "concept": "Event traces, bounded watchdogs, sender counts, and the Crabrix debugger's active poll stack",
    "minutes": 25,
    "summary": "A stuck async program does not crash, it waits. Make the waiting visible with traces and counts, then confirm it with breakpoints.",
    "rule": "Log before every await that can wait, bound every wait you test, and count the handles that keep a resource open.",
    "explanation": [
        "A stuck async program does not crash; it waits. On a current-thread runtime, when every task waits for something that will never happen, `block_on` never returns: no output, no CPU use. In Crabrix the run ends at the execution deadline instead. The usual causes: a channel that never closes because a `Sender` is still alive somewhere (a clone in a struct, a metrics handle, a task that never ends); a `oneshot` that is never answered and never dropped; a task waiting for a permit that it, or its caller, still holds; two tasks awaiting each other. A blocking loop also freezes the runtime, but it burns CPU instead of idling.",
        "Make waiting visible with an event trace. Record a line before every `.await` that can wait (\"worker: waiting in recv\") and after it returns. The last line of each task's trace tells you where that task is parked. Never await forever in a test or a lab: the bounded watchdog `finished_within(&handle, turns)` gives a task a number of scheduler turns and then reports instead of hanging. Report the counts that explain a wait: `Sender::strong_count()` (or `Receiver::sender_strong_count()`), `capacity()`, `Semaphore::available_permits()`, `JoinSet::len()`.",
        "The Crabrix debugger adds a second view. Debug compiles the same project with source checkpoints. You tap the gutter to set breakpoints, use Continue, Step over, Step into, Step out, Pause and Stop, read the call frames, and inspect locals: primitives, `String`, `Vec`, arrays, `Option` and concrete local structs, with bounded previews (16 fields or elements, four levels, 256 bytes; opaque fields show as not inspected). Async functions are stepped like ordinary ones.",
        "One detail matters for tasks. The call frames are the active poll stack: a frame is entered when a future is polled and left when that poll returns. A task suspended in `recv().await` is not being polled, so it is not on the stack at all. The debugger answers \"what is running now, with which values\", not \"which tasks exist\": it is not a Tokio task list or a profiler. Tokio's internals and macro expansions are not stepped, generic or moved values can stay opaque, there are no watch expressions, Debug can change timing, a pause expires after 30 minutes, and editing the source stops the session.",
        "Apply both views to the lab. Run it: the trace ends with \"worker: waiting in recv (total 15)\" after \"main: producer done, dropped its sender\", and the report says one sender is still alive. With the debugger, set a breakpoint on the line after `rx.recv().await` in `worker` and Continue: it stops five times, with `job` 1 to 5 and `total` growing, and then never again. Set another on the `return Err(...)` line in `pipeline`: the local `senders` is 1, although main dropped `tx`. Something else owns a `Sender`.",
        "Find the owner and fix it. A `WeakSender` (from `tx.downgrade()`) does not keep the channel open: `upgrade()` returns a `Sender` only while a real one is alive. Holding a weak sender in `Metrics`, or dropping the metrics before waiting, lets the worker see `None` and exit. Run until it prints `tokio-stuck-task-debugging: ok`.",
        "Terminal practice: `cargo run` prints the trace; `grep -n \"clone()\" src/main.rs` and `grep -n \"Sender\" src/main.rs` find every handle to the queue. After the fix, `cargo test` passes both tests.",
    ],
    "example": """use tokio::runtime::Builder;
use tokio::sync::mpsc;

fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let (tx, mut rx) = mpsc::channel::<u32>(4);
        let observer = tx.downgrade(); // does not keep the queue open
        let worker = tokio::spawn(async move {
            let mut n = 0;
            while let Some(job) = rx.recv().await {
                println!("worker: got {job}");
                n += 1;
            }
            println!("worker: channel closed");
            n
        });
        for job in 1..=3 {
            tx.send(job).await.unwrap();
        }
        println!("strong senders: {}", tx.strong_count());
        drop(tx);
        println!("observer can upgrade: {}", observer.upgrade().is_some());
        println!("worker handled {}", worker.await.unwrap());
    });
}
""",
    "example_caption": "A weak sender observes the queue without keeping it open, so the worker sees the channel close once the only strong sender is dropped.",
    "practice": """struct Metrics {
    queue: mpsc::Sender<u32>,
}

let (tx, rx) = mpsc::channel(4);
let metrics = Metrics { queue: tx.clone() };
let worker = tokio::spawn(worker(rx));
// ... send jobs ...
drop(tx);
worker.await.unwrap(); // returns?""",
    "task": "Run the starter and read its trace and report. Use Debug with a breakpoint after `rx.recv().await` to confirm where the worker waits. Then fix the cause so the worker sees the channel close. Run until it prints `tokio-stuck-task-debugging: ok`, then run `cargo test`.",
    "success": "The trace ends with \"worker: queue closed, exiting\", Run prints `tokio-stuck-task-debugging: ok total=15`, and both tests pass.",
    "question": "In the Crabrix debugger you pause while the worker task is suspended in `rx.recv().await`. Where does the worker appear in the call frames?",
    "answers": [
        "As the top frame, inside Tokio's channel code",
        "In a separate list of all Tokio tasks",
        "As a frame marked as waiting",
        "Nowhere: the frames are the active poll stack, and a suspended future is not being polled",
    ],
    "correct": 3,
    "feedback": "The debugger shows only futures being polled right now. Find a parked task from the last line of its trace, or from a breakpoint after its await that stops being hit.",
    "recall": [
        {"question": "The trace says the producer dropped its sender, yet the worker still waits in `recv`. What do you check first?",
         "answer": "How many senders are still alive: `strong_count()` on a sender or `sender_strong_count()` on the receiver. Above zero means another handle (a clone in a struct or task) keeps the channel open, so `recv` never returns `None`."},
        {"question": "How does a `WeakSender` let a metrics object watch a queue without keeping it open?",
         "answer": "It does not count as a sender. `upgrade()` returns a real `Sender` only while a strong one exists, so the channel closes when the producers are done.",
         "code": "let weak = tx.downgrade();\ndrop(tx);\nassert!(weak.upgrade().is_none());"},
    ],
    "misconception": "If a task were stuck, the debugger's call frames would show where it is waiting.",
    "correction": "The frames are the active poll stack. A suspended task is not polled, so it is absent; traces, counts and breakpoints that stop being hit locate it.",
    "trace": [
        ("Symptom", "The watchdog gives the worker 200 turns; it is still running, so `pipeline` returns the stuck report."),
        ("Trace", "The worker's last event is \"waiting in recv (total 15)\": all five jobs arrived, then it parked."),
        ("Count", "`strong_count` reports one live sender although main dropped `tx`: the clone inside `Metrics`."),
        ("Fix", "`Metrics` holds `tx.downgrade()`; the last strong sender drops, `recv` returns `None`, the worker exits."),
    ],
    "transfer": "Introduce a different stuck state: the worker waits for a semaphore permit that `main` holds while it waits for the worker. Add one trace line that would reveal it, and say which count you would print.",
}

DESKTOP_RUNTIME = {
    "id": "tokio-desktop-runtime",
    "lab": False,
    "title": "The Same Design on a Desktop Runtime",
    "concept": "#[tokio::main], multi-thread scheduling, select!, time and spawn_blocking",
    "minutes": 16,
    "summary": "Everything from the device profile runs unchanged on a desktop; the desktop adds macros, threads, timers and I/O, and removes determinism.",
    "rule": "Desktop Tokio adds `select!`, timers and threads, but the queue bound, the drain protocol and cancel safety stay the same.",
    "explanation": [
        "This lesson is desktop-only: its example needs `tokio = { version = \"1\", features = [\"full\"] }`, which the device's local Cargo profile does not include. There is no device project; read it, compare it with the labs, and answer the question.",
        "The device profile is a strict subset of Tokio, so everything you built runs unchanged on a desktop. The full feature set adds `#[tokio::main]` and `#[tokio::test]` (macros), the multi-thread work-stealing runtime (`rt-multi-thread`), `tokio::time` (`sleep`, `timeout`, `interval`), `select!`, `join!` and `try_join!`, `spawn_blocking` backed by real threads, and the `net`, `fs`, `io` and `signal` modules.",
        "`#[tokio::main]` builds a multi-thread runtime by default, with one worker thread per CPU core. Tasks then run in parallel, and a spawned task may start on another worker before `spawn` even returns. The orders you predicted in this course are no longer deterministic: tests should assert invariants (nothing lost, the queue never above its bound, results complete) rather than an exact interleaving. `Send` bounds now matter for real: holding a `std::sync::MutexGuard` or an `Rc` across an `.await` makes the future `!Send`, and `tokio::spawn` rejects it. `#[tokio::test]` uses a current-thread runtime unless you write `flavor = \"multi_thread\"`.",
        "`select!` replaces the hand-written `next_event`. It polls its branches in random order unless the first line is `biased;`, returns the first ready one and drops the others, so every branch must be cancel-safe: exactly the rules from the cancellation lesson. A branch whose pattern does not match (for example `Some(job) = rx.recv()` when `recv` returns `None`) is disabled, and `else` runs when every branch is disabled.",
        "Timers replace the yield-based tools. `tokio::time::timeout(duration, handle)` replaces the turn-counting watchdog, and it drops the future it wraps at the deadline, so cancel safety applies again. `interval` replaces a heartbeat that yields in a loop, and `sleep` replaces both `std::thread::sleep` and busy-waiting. Blocking work goes to `spawn_blocking`, to `block_in_place` on a multi-thread runtime, or to dedicated threads that report back over a `oneshot`.",
        "Shutdown keeps the same protocol. `tokio::signal::ctrl_c().await` becomes the event that sends `true` on the `watch` channel; the worker still closes its queue and drains it; `JoinSet::shutdown().await` aborts and awaits whatever must not outlive the program. For observation, the `tracing` crate records structured events with spans per task instead of a printed vector, and tokio-console (with the console-subscriber crate and the `tokio_unstable` cfg) lists live tasks with their poll counts: the task list that the on-device debugger deliberately does not claim to be.",
    ],
    "example": """// Desktop only: tokio = { version = "1", features = ["full"] }
use std::time::Duration;
use tokio::sync::{mpsc, watch};

#[tokio::main]
async fn main() {
    let (tx, mut rx) = mpsc::channel::<u32>(4);
    let (stop, mut stopped) = watch::channel(false);
    let worker = tokio::spawn(async move {
        let mut done = 0;
        loop {
            tokio::select! {
                biased;
                _ = stopped.changed() => break,
                Some(job) = rx.recv() => done += job,
                else => break,
            }
        }
        rx.close();
        while let Some(job) = rx.recv().await {
            done += job;
        }
        done
    });
    for job in 1..=5 {
        tx.send(job).await.unwrap();
    }
    tokio::time::sleep(Duration::from_millis(10)).await;
    stop.send(true).unwrap();
    println!("done {}", worker.await.unwrap());
}
""",
    "example_caption": "Desktop only: `select!` with `biased;` replaces `next_event`, a timer replaces yields, and the close-and-drain shutdown stays the same.",
    "practice": """let guard = shared.lock().unwrap();
let next = fetch(guard.id).await;
guard.apply(next);""",
    "task": "Read the desktop example and map it to the device labs: which lines replace `next_event`, which tool replaces `finished_within`, and which values must be `Send` once tasks run on several threads. Then answer the question.",
    "success": "You can say which parts of the final lab change on a desktop runtime and which invariants your tests must assert instead of exact orders.",
    "question": "You move the final lab to `#[tokio::main]` with the default multi-thread runtime. What must change in how you test it?",
    "answers": [
        "Exact event orders and wait counts are no longer deterministic, so assert invariants such as no lost message and the queue bound",
        "Nothing; every interleaving stays identical",
        "Bounded channels stop applying backpressure",
        "Semaphores are no longer needed because tasks run in parallel",
    ],
    "correct": 0,
    "feedback": "Parallel workers make interleavings vary between runs. The bound, the drain and the accepted-equals-processed contract still hold and are what tests should check.",
    "recall": [
        {"question": "What does `biased;` change in a `tokio::select!`?",
         "answer": "Branches are polled top to bottom instead of in random order. Putting the stop branch first gives a stop-first worker, exactly like the lab's hand-written `next_event`."},
        {"question": "Why does holding a `std::sync::MutexGuard` across an `.await` break `tokio::spawn` on a desktop runtime?",
         "answer": "The guard is not `Send`, so the future holding it across the await is not `Send`, and `tokio::spawn` requires `Send` futures that may move between worker threads. Drop the guard before awaiting, or restructure the code.",
         "code": "let id = shared.lock().unwrap().id; // guard dropped\nlet next = fetch(id).await;"},
    ],
    "misconception": "A multi-thread runtime makes the producer and consumer problem go away.",
    "correction": "Parallelism changes timing, not the design. A bounded queue, a stop signal, close-and-drain and cancel-safe branches are still required.",
    "trace": [
        ("Macro", "`#[tokio::main]` builds a multi-thread runtime and blocks on the body of `main`."),
        ("Select", "`biased;` polls `changed()` first, then `recv()`; the losing future is dropped."),
        ("Timer", "`sleep` lets the worker drain the queue without busy-waiting on yields."),
        ("Drain", "After the stop branch wins, `close` and the drain loop still account for every job: done 15."),
    ],
    "transfer": "Rewrite the final lab's watchdog with `tokio::time::timeout` and its stop with `tokio::signal::ctrl_c()` on paper. Mark every future that can now be dropped by a timer and check that each one is cancel-safe.",
}

PRODUCER_CONSUMER_LAB = {
    "id": "tokio-producer-consumer-lab",
    "lab": True,
    "title": "Final Lab: Producer Faster than Consumer",
    "concept": "Bounded queue, measured waits, a permit-limited worker, a watch stop and a lossless drain",
    "minutes": 35,
    "summary": "Build the whole pipeline: a fast producer, a bounded queue, a worker limited to two jobs, a stop signal mid-stream, and proof that nothing accepted is lost.",
    "rule": "Every message whose `send` returned `Ok` is processed exactly once, and no refused message is ever counted as accepted.",
    "explanation": [
        "This lab assembles the course. A producer offers 40 items, far faster than the worker can process them. The queue holds 4. The worker runs at most 2 jobs at once, each lasting four scheduler turns. After 12 items have been processed, the worker reports a milestone and `main` sends the stop signal, so the stop arrives in the middle of the stream, while the queue is full and the producer is waiting.",
        "Each primitive has one job. The bounded `mpsc::channel(4)` caps waiting work, and its `Full` results show where the producer waits. The `Semaphore` with two permits caps work in flight; because the worker acquires a permit before it receives the next message, a busy worker leaves the queue full and the producer parked: backpressure from the jobs all the way back to the producer. `next_event` waits for a stop or a message with stop first. The `watch` channel carries the stop. The `oneshot` carries the single milestone event. The `JoinSet` owns the in-flight jobs. A second, late producer stays alive after the stop, so only an explicit `close` can end the drain.",
        "You implement two functions. `produce` checks the stop flag before each item, tries `try_send`, counts `Full` and then waits with `send().await`, records accepted items only on `Ok`, and on a failed send records the refused item and stops. `shutdown` closes the receiver, drains every queued item through `spawn_job` with a permit (counting `drained`), and then awaits every job with `join_next`, pushing results into `processed`.",
        "The order inside `shutdown` matters. Closing first refuses the waiting producer and the late producer, so the drain has an end. Draining before joining makes sure queued items are started, not forgotten. Joining last makes sure every started job finishes and is counted. A send that was waiting on the full queue when the queue closed returns `Err`: that item is refused, not lost, because the producer never received `Ok` for it.",
        "The assertions encode the contract: the sorted processed items equal the accepted items exactly; the producer waited at least once; the stop came mid-stream (at least 12 but fewer than 40 accepted); and the peak number of jobs in flight equals the limit of 2. A correct solution prints a line like `accepted 19 (full waits 8, refused Some(19)); processed 19, drained 4, peak in flight 2` before the success line. Read it as a trace: how many items the queue accepted, how often the producer waited, which item was refused at the close, and how many items were still queued when the stop arrived.",
        "If the run fails, use the course's tools in order: read the printed numbers, run the unit tests (`cargo test producer` tests only `produce`, `cargo test shutdown` only `shutdown`), and in Debug set a breakpoint on the first line of your drain loop and count how often Continue stops there. A missing `close` shows up as the watchdog assertion instead of a hang.",
        "Terminal practice: `cargo run`, `cargo test`, then `cargo fmt --check` to confirm the formatting before you call it done. `grep -n \"TODO\" src/main.rs` lists anything you have not finished.",
    ],
    "example": """use tokio::runtime::Builder;
use tokio::sync::mpsc;

// The contract: every message whose send returned Ok is processed.
fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let (tx, mut rx) = mpsc::channel::<u32>(2);
        let mut accepted = Vec::new();
        for item in 0..3 {
            if tx.try_send(item).is_ok() {
                accepted.push(item);
            }
        }
        rx.close(); // 1. stop admission
        assert!(tx.try_send(99).is_err()); // refused, not lost
        let mut processed = Vec::new();
        while let Some(item) = rx.recv().await {
            processed.push(item); // 2. drain what was accepted
        }
        assert_eq!(processed, accepted); // 3. account for every item
        println!("accepted {accepted:?}, processed {processed:?}");
    });
}
""",
    "example_caption": "The contract in miniature: only `Ok` sends are accepted, close refuses the rest, and the drain returns exactly the accepted items.",
    "practice": """// Stop arrives: 3 items queued,
// item 19 waits in send().await.
rx.close();
// What does the waiting send return?
// Which items does the drain return?
while let Some(item) = rx.recv().await {
    spawn_job(&mut jobs, permit(), item);
}""",
    "task": "Implement `produce` and `shutdown` as their comments describe. Run until it prints `tokio-producer-consumer-lab: ok`, then run `cargo test` and `cargo fmt --check`.",
    "success": "Run prints the accepted, waited, refused, processed and drained counts, then `tokio-producer-consumer-lab: ok accepted=N processed=N` with equal numbers; all four tests pass.",
    "question": "The worker receives the stop while three items are queued and the producer is waiting in `send().await` with a fourth. After a correct shutdown, which items count as accepted?",
    "answers": [
        "All four",
        "None; a stop discards the queue",
        "The three queued items; the waiting send returns `Err` when the queue closes, so its item was refused, not lost",
        "Only the items processed before the stop",
    ],
    "correct": 2,
    "feedback": "Accepted means `send` returned `Ok`. The three queued items were accepted and are drained; the waiting send gets `Err` at the close and the producer still holds that item.",
    "recall": [
        {"question": "In the final lab, why must the worker's `shutdown` close the receiver before draining it?",
         "answer": "A late producer keeps a `Sender` alive after the stop, so `recv` would never return `None` and the drain would never end. Closing refuses every later send, while the queued, already accepted items are still received."},
        {"question": "How does a busy worker make the producer wait, even though they share no lock?",
         "answer": "The worker acquires a permit before receiving the next message. With both permits taken it stops receiving, the bounded queue fills, and the producer's `send().await` waits: backpressure travels from the jobs through the queue to the producer."},
    ],
    "misconception": "Stopping a pipeline means discarding what is in flight; some loss at shutdown is normal.",
    "correction": "A graceful stop refuses new work, drains what was accepted and finishes started jobs. Loss happens only when a receiver or a future holding messages is dropped.",
    "trace": [
        ("Pressure", "The queue of 4 fills quickly; each further `try_send` returns `Full` and the producer parks in `send().await`."),
        ("Milestone", "After 12 processed items the worker sends the `oneshot` milestone; `main` sends `true` on the watch channel."),
        ("Stop", "`next_event` returns `Stop`; `shutdown` closes the queue and the waiting send returns `Err`, which is recorded as refused."),
        ("Drain and join", "The queued items are drained through permits, every job is joined, and processed equals accepted."),
    ],
    "transfer": "Add a second producer task with its own items. Decide how `run` should collect both producers' accepted lists, and say which assertion proves that neither producer's accepted items were lost.",
}

LESSONS = [ONESHOT_REPLY, STUCK_TASK_DEBUGGING, DESKTOP_RUNTIME, PRODUCER_CONSUMER_LAB]
