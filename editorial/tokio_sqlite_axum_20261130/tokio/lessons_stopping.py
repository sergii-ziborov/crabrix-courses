"""Unit 3: stop signals, cancellation safety, and blocking code."""

WATCH_SHUTDOWN = {
    "id": "tokio-watch-shutdown",
    "lab": True,
    "title": "Stop Signals with watch",
    "concept": "watch::channel, changed and borrow_and_update, a select written with poll_fn, close then drain",
    "minutes": 24,
    "summary": "A `watch` channel is a natural stop flag; a graceful stop closes the queue and drains it instead of walking away from accepted messages.",
    "rule": "On a stop signal, close the receiver first and then drain it: late sends are refused, accepted messages are still processed.",
    "explanation": [
        "A `watch` channel holds one value. `watch::channel(false)` returns a `Sender` and a `Receiver`; receivers can be cloned, and each one remembers which version of the value it has seen. `send(value)` replaces the value and wakes the receivers (it returns `Err` when no receiver is left; `send_replace` sets the value regardless). `changed().await` completes when a version newer than the one this receiver has seen exists, and returns `Err` when the sender has been dropped. `borrow()` reads the value without marking it seen; `borrow_and_update()` reads it and marks it seen. `wait_for(|stop| *stop)` checks the current value first and then waits until the predicate holds.",
        "That makes `watch` a good fit for shutdown. A stop flag is state, not a stream of events: a receiver that looks late still sees the current value, and skipped intermediate values do not matter. (For a sequence of events where every item counts, use `mpsc`.) A dropped sender is observable too: `changed` returns `Err`, so a supervisor that disappears can be treated as a stop.",
        "The worker must wait for two things at once: the next message and the stop signal. On a desktop you would write `tokio::select!` with `biased;` and two branches. The device profile has no Tokio macros, so the lab provides `next_event`, written with `std::future::poll_fn`: on every poll it polls the `changed()` future first and then `rx.poll_recv(cx)`, returns the first one that is ready, and drops the other. That is what `select!` does. It is only correct because both futures are cancel-safe, which the next lesson examines.",
        "A graceful stop is a protocol: signal, stop admission, drain, finish in-flight work, report. On `Stop` the worker calls `rx.close()`. From then on a late producer's `send` returns `Err`: refused, and the producer knows it. Everything already in the buffer was accepted, so the worker drains it with `recv` until `None`. Returning straight away instead would drop the receiver with accepted messages inside it. Waiting for every sender to be dropped (without `close`) works only if every producer cooperates; a single sender that lives on (another subsystem, a metrics handle, the late producer in this lab) keeps the worker waiting forever.",
        "The lab keeps the producer's sender alive on purpose and uses a bounded watchdog, `finished_within`, that gives the worker up to 1,000 scheduler turns. If the worker never finishes, you get an assertion that says what is wrong instead of a program that hangs. The stop branch in `next_event` is polled first, so when the stop arrives the six messages are still queued and `on_stop` must drain them.",
        "Implement `on_stop`: `rx.close()`, then push every remaining message into `done`. The assertions require all six accepted messages and refuse to count the late `99`.",
        "Terminal practice: `cargo test on_stop` runs the test that checks refusal after close. Then delete the `rx.close();` line, `cargo run`, and read the watchdog message; put the line back. `grep -n \"poll_recv\" src/main.rs` finds the hand-written select.",
    ],
    "example": """use tokio::runtime::Builder;
use tokio::sync::watch;

fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let (stop, mut stopped) = watch::channel(false);
        let worker = tokio::spawn(async move {
            let mut rounds = 0;
            while !*stopped.borrow_and_update() {
                rounds += 1;
                // Wait until the value changes or the sender is gone.
                if stopped.changed().await.is_err() {
                    break;
                }
            }
            rounds
        });
        tokio::task::yield_now().await;
        stop.send(true).unwrap();
        let rounds = worker.await.unwrap();
        println!("worker stopped after {rounds} round(s)");
    });
}
""",
    "example_caption": "The worker reads the flag, waits in `changed()`, wakes when main sends `true`, and exits after one round.",
    "practice": """Event::Stop => {
    // Version A
    return done;
    // Version B
    // rx.close();
    // while let Some(m) = rx.recv().await {
    //     done.push(m);
    // }
    // return done;
}""",
    "task": "Implement `on_stop` in the project: close the receiver, then drain every remaining message into `done`. Run until it prints `tokio-watch-shutdown: ok`, then run `cargo test`.",
    "success": "Run prints `accepted 6, processed [1, 2, 3, 4, 5, 6]` and `tokio-watch-shutdown: ok`; the late 99 is refused, not lost.",
    "question": "Why does the worker call `rx.close()` before draining, instead of simply waiting for `recv` to return `None`?",
    "answers": [
        "`recv` never returns `None` on a bounded channel",
        "`close` empties the buffer faster",
        "A `watch` receiver requires it",
        "Another sender may stay alive indefinitely; `close` refuses new sends so the drain has an end, while queued messages stay receivable",
    ],
    "correct": 3,
    "feedback": "`recv` returns `None` only when no sender is left or the channel is closed. Closing makes the end of the drain independent of every producer, and nothing accepted is lost.",
    "recall": [
        {"question": "What is the difference between `borrow()` and `borrow_and_update()` on a `watch::Receiver`?",
         "answer": "Both read the current value. `borrow_and_update()` also marks that version as seen, so the next `changed().await` waits for a newer one; `borrow()` leaves it unseen, so `changed()` would complete at once."},
        {"question": "Why is `watch` suitable for a stop flag but not for a stream of jobs?",
         "answer": "It keeps only the latest value. Skipping intermediate values is harmless for state such as \"stop now\", and late receivers still see it. Jobs are events where every item counts, so they belong in an `mpsc` queue."},
    ],
    "misconception": "On a stop signal the worker can return at once; whatever is still queued does not matter.",
    "correction": "Queued messages were accepted: their senders got `Ok`. Close the receiver to refuse new ones, then drain the queue before returning.",
    "trace": [
        ("Accept", "Main sends 1 to 6 into a queue of 8; every `send` returns `Ok`, so all six are accepted."),
        ("Signal", "Main sends `true` on the watch channel and yields; the worker wakes."),
        ("Stop first", "`next_event` polls the stop branch first and returns `Stop` while six messages are queued."),
        ("Close and drain", "`on_stop` closes the queue, drains 1 to 6, and the late `send(99)` returns `Err`."),
    ],
    "transfer": "Swap the two polls in `next_event` so messages are checked before the stop signal. Predict whether `on_stop` still drains anything in this scenario, and say which order you want when the queue is never empty.",
}

CANCEL_SAFETY = {
    "id": "tokio-cancel-safety",
    "lab": True,
    "title": "What a Dropped Future Loses",
    "concept": "Cancel-safe primitives, unsafe compositions, and state kept outside the future",
    "minutes": 24,
    "summary": "A future can be dropped at any `.await`. `recv` is cancel-safe, but a batch that holds received messages in a local is not.",
    "rule": "Anything a future has already taken from the outside world must live outside that future before its next `.await`.",
    "explanation": [
        "A future can be dropped at any `.await` where it is suspended. The code after that point never runs and its local variables are dropped. Futures are dropped by the losing branches of `select!`, by timeouts (`tokio::time::timeout` on a desktop), by `JoinHandle::abort` and dropped `JoinSet`s for whole tasks, by runtime shutdown, and by hand-written races such as the lab's `race` function.",
        "A future is cancel-safe when dropping it at its await point loses nothing. Tokio documents this per method. `Receiver::recv` and `recv_many` are cancel-safe: a message is either returned or stays in the queue. `watch::Receiver::changed` is cancel-safe. `Sender::send` is not quite: if it is dropped before completing, the message was not sent, but the value you moved into the future is dropped with it. The cancel-safe pattern is `let permit = tx.reserve().await?; permit.send(value);` because the value is only moved once the slot is guaranteed; a dropped `reserve` loses only its place in line. `Semaphore::acquire` likewise loses its place in the fair queue.",
        "Your own async functions are not cancel-safe just because every call inside them is. A function that receives three messages into a local `Vec` holds state across its awaits. Each `recv` is safe, but if the future is dropped while waiting for the third message, the first two have left the queue and live only inside the dropped future. They are gone, and nobody gets an error.",
        "Three fixes cover most cases. Keep progress outside the future: pass a caller-owned `&mut Vec`, and push each message into it immediately, so a dropped future leaves the buffer intact (the lab's fix). Race only the cancel-safe part: wait for the first message in the race, then finish the batch without racing. Or restructure so the branch that can lose is a primitive documented as cancel-safe.",
        "In the lab the worker reads batches of three with `fill_batch`, raced against the stop signal. The starter collects into a local vector and copies it into `batch` only at the end. Five messages are sent: the first batch `[1, 2, 3]` completes, the second holds 4 and 5 and waits for a sixth. The stop signal drops it, and the run reports `lost [4, 5]`. Fix `fill_batch` so every received message lands in the caller's `batch` at once; the stop branch already keeps the partial batch and drains the rest.",
        "Terminal practice: `cargo run` first and read the loss report; `cargo test dropped_fill` runs the unit test that polls `fill_batch` once and then drops it, which isolates the bug from the scheduler. `cargo test` must pass all three tests after the fix.",
    ],
    "example": """use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::Poll;
use tokio::runtime::Builder;
use tokio::sync::mpsc;

async fn read_two(rx: &mut mpsc::Receiver<u32>) -> Vec<u32> {
    let mut got = Vec::new(); // lives inside the future
    while got.len() < 2 {
        got.push(rx.recv().await.unwrap());
    }
    got
}

fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let (tx, mut rx) = mpsc::channel(4);
        tx.send(1).await.unwrap();
        {
            let mut fut = pin!(read_two(&mut rx));
            // One poll takes 1, then waits for a second message.
            poll_fn(|cx| {
                assert!(fut.as_mut().poll(cx).is_pending());
                Poll::Ready(())
            })
            .await;
        } // dropped here: message 1 is gone with it
        tx.send(2).await.unwrap();
        println!("next message: {:?}", rx.recv().await);
    });
}
""",
    "example_caption": "One poll moves message 1 into the future's local vector; dropping the future loses it, so the queue's next message is 2.",
    "practice": """async fn fill_batch(
    rx: &mut Receiver<u32>,
    batch: &mut Vec<u32>,
    n: usize,
) -> bool {
    let mut local = Vec::new();
    while batch.len() + local.len() < n {
        match rx.recv().await {
            Some(m) => local.push(m),
            None => break,
        }
    }
    batch.extend(local);
    true
}""",
    "task": "Run the starter and read which messages it loses. Then change `fill_batch` so each received message is pushed into the caller-owned `batch` immediately. Run until it prints `tokio-cancel-safety: ok`, then run `cargo test`.",
    "success": "Run prints `processed [1, 2, 3, 4, 5]` and `tokio-cancel-safety: ok`; the dropped-fill test keeps the message it received.",
    "question": "Which of these, dropped while it waits, can lose a value the caller already handed over?",
    "answers": [
        "`rx.recv().await` on an `mpsc::Receiver`",
        "`stop.changed().await` on a `watch::Receiver`",
        "`tx.send(message).await` on a full channel: the message moved into the future is dropped with it",
        "`tx.reserve().await`, followed later by `permit.send(message)`",
    ],
    "correct": 2,
    "feedback": "`recv`, `changed` and `reserve` are cancel-safe. A dropped `send` did not deliver its message, but the message was moved into the future and is dropped with it.",
    "recall": [
        {"question": "Each `recv` is cancel-safe. Why is an async function that receives three messages into a local `Vec` not?",
         "answer": "The messages it already received have left the queue and live only in the function's local state. If the future is dropped while waiting for the third, that state is dropped too, so two accepted messages disappear without an error."},
        {"question": "How do you send without losing the message if the sending future may be cancelled?",
         "answer": "Reserve the slot first and send synchronously: dropping `reserve()` loses only its place in line, and `permit.send(value)` cannot wait or fail.",
         "code": "let permit = tx.reserve().await?;\npermit.send(value);"},
    ],
    "misconception": "If every `.await` inside my function is cancel-safe, my function is cancel-safe too.",
    "correction": "Cancel safety is about state between awaits. Anything the function has taken in and keeps in its locals is lost when the future is dropped.",
    "trace": [
        ("First batch", "`fill_batch` receives 1, 2 and 3 and returns; the worker appends them to `processed`."),
        ("Partial batch", "The next `fill_batch` receives 4 and 5, then waits in `recv` for a sixth message."),
        ("Stop", "The stop branch wins the race and the `fill_batch` future is dropped where it waits."),
        ("Account", "With a local vector, 4 and 5 vanish. With the caller-owned `batch`, the stop branch appends them."),
    ],
    "transfer": "Rewrite the worker so it races only the wait for the first message of a batch and then fills the rest without racing. Explain what it costs when a stop arrives while a batch is half full.",
}

BLOCKING_IN_ASYNC = {
    "id": "tokio-blocking-in-async",
    "lab": True,
    "title": "Blocking Code Stalls a Current-Thread Runtime",
    "concept": "Cooperative scheduling, heartbeat traces, chunked work with yield_now, desktop spawn_blocking",
    "minutes": 22,
    "summary": "Code between two awaits runs without interruption. On one thread, a long loop freezes every task; on the device you split it and yield.",
    "rule": "Never run long work between two awaits on a current-thread runtime: split it into chunks and `yield_now().await` between them.",
    "explanation": [
        "Async scheduling is cooperative. A task gives the thread back only at an `.await` that returns `Pending`; everything between two awaits runs without interruption. On a current-thread runtime there is one thread, so a long CPU loop, a blocking standard-library call (`std::thread::sleep`, synchronous file or network I/O, a contended `std::sync::Mutex`) or a busy-wait freezes every task: the consumer does not drain its queue and the worker does not notice the stop signal. Tokio cannot preempt that code. Its cooperative budget only makes Tokio's own resources yield now and then; it cannot interrupt your loop.",
        "You can measure the freeze. The lab runs a heartbeat task that counts its own turns and yields after each one. While the blocking checksum runs, the counter does not move at all: zero ticks. A flat line in an otherwise steady trace is the signature of a blocked runtime.",
        "On the device the profile has no native threads, so there is nowhere to move blocking work. Make it cooperative instead: process the input in chunks and call `yield_now().await` between chunks. The total time grows slightly; in exchange every other task gets a turn after every chunk. Size the chunks so one chunk is shorter than the delay you can accept elsewhere. Avoid blocking standard-library calls inside tasks altogether, and do heavy synchronous preparation before entering `block_on` or after it returns.",
        "On a desktop (not available on the device) you have more tools. `tokio::task::spawn_blocking(move || work())` runs a closure on a separate pool of blocking threads and returns a `JoinHandle`; it suits blocking I/O and short CPU bursts, and a started blocking closure cannot be aborted. `tokio::task::block_in_place` works only on the multi-thread runtime and panics on a current-thread one. For sustained CPU-heavy work, use a dedicated thread pool (for example rayon) or a `std::thread` that sends its result back over a `oneshot`. Use `tokio::time::sleep` instead of `std::thread::sleep`. A multi-thread runtime hides the problem longer, but a worker thread stuck in blocking code still cannot run the tasks queued on it.",
        "The lab first runs the blocking checksum next to the heartbeat and asserts zero ticks, then runs your cooperative version and asserts the same checksum with at least 19 ticks during 20 chunks. Implement `checksum_cooperatively` with `data.chunks(chunk)`, folding each chunk with `mix` and yielding after it.",
        "Terminal practice: `cargo run` prints both tick counts. Change `CHUNK` to 40_000 (one chunk) and run to see the ticks collapse, then restore it. `cargo test heartbeat` runs the test that checks the heartbeat keeps running.",
    ],
    "example": """use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::runtime::Builder;
use tokio::task::yield_now;

fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let ticks = Arc::new(AtomicUsize::new(0));
        let beat = ticks.clone();
        tokio::spawn(async move {
            loop {
                beat.fetch_add(1, Ordering::SeqCst);
                yield_now().await;
            }
        });
        yield_now().await;
        let start = ticks.load(Ordering::SeqCst);
        let sum: u64 = (0..50_000u64).sum(); // no await: nobody else runs
        let after_loop = ticks.load(Ordering::SeqCst);
        for _ in 0..5 {
            yield_now().await; // five cooperative pauses
        }
        let after_yields = ticks.load(Ordering::SeqCst);
        println!("sum {sum}: ticks during loop {}, during yields {}",
            after_loop - start, after_yields - after_loop);
    });
}
""",
    "example_caption": "The heartbeat gets no turn while the loop runs and one turn per `yield_now` afterwards.",
    "practice": """let report = tokio::spawn(async move {
    let mut acc = 0u64;
    for value in huge_input {
        acc = acc.wrapping_mul(31).wrapping_add(value);
    }
    acc
});
// Meanwhile a consumer task should
// keep draining its queue.""",
    "task": "Implement `checksum_cooperatively`: fold each `data.chunks(chunk)` with `mix` and `yield_now().await` after every chunk. Run until it prints `tokio-blocking-in-async: ok`, then run `cargo test`.",
    "success": "Run prints 0 heartbeat ticks for the blocking version, 20 for yours, and `tokio-blocking-in-async: ok`.",
    "question": "On a current-thread runtime, one task runs a two-second loop with no `.await`. What happens to a consumer task during those two seconds?",
    "answers": [
        "It runs normally on another thread",
        "Tokio preempts the loop every few milliseconds",
        "It gets no turns until the loop ends, because only an `.await` that waits gives the thread back",
        "Tokio moves the loop to `spawn_blocking` automatically",
    ],
    "correct": 2,
    "feedback": "Scheduling is cooperative and there is one thread. The loop must yield, or on a desktop move to `spawn_blocking` or a dedicated thread.",
    "recall": [
        {"question": "What does a heartbeat task's counter show while a blocking loop runs on a current-thread runtime?",
         "answer": "It stops: zero ticks for the whole loop, because the heartbeat never gets a turn. A flat stretch in an otherwise steady trace is how a blocked runtime shows up."},
        {"question": "Why is `spawn_blocking` not the fix on the device, and what is?",
         "answer": "The device profile has no native threads, so there is no blocking pool to move work to. Split the work into chunks and `yield_now().await` between them so other tasks run after every chunk."},
    ],
    "misconception": "Tokio will interrupt a long-running task so other tasks still get time.",
    "correction": "Tokio cannot preempt code between awaits. A task must reach an `.await` that waits, or the work must run somewhere else.",
    "trace": [
        ("Heartbeat", "A spawned task adds 1 and yields in a loop; main yields once so it starts."),
        ("Blocking run", "`checksum_blocking` folds 40,000 values in one poll; the heartbeat count does not change."),
        ("Cooperative run", "`checksum_cooperatively` folds 2,000 values, yields, and the heartbeat ticks once per chunk."),
        ("Compare", "Both checksums are equal; ticks went from 0 to 20 without changing the result."),
    ],
    "transfer": "Run with `CHUNK` set to 500, 2_000 and 10_000 and record the heartbeat ticks. Explain the trade-off between total work time and how soon a waiting stop signal would be noticed.",
}

LESSONS = [WATCH_SHUTDOWN, CANCEL_SAFETY, BLOCKING_IN_ASYNC]
