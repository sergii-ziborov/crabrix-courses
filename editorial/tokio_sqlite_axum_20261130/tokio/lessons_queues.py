"""Unit 2: a bounded queue, measured backpressure, a concurrency limit, and batching."""

BOUNDED_CHANNEL = {
    "id": "tokio-bounded-channel",
    "lab": True,
    "title": "A Bounded Queue and What Closing Means",
    "concept": "mpsc::channel(capacity), try_send, capacity and Receiver::close",
    "minutes": 20,
    "summary": "A bounded `mpsc` queue caps how much work can pile up, and `close` lets a consumer stop admission without losing what was already accepted.",
    "rule": "A message is accepted when `send` returns `Ok`; closing the receiver refuses new messages but keeps every accepted one receivable.",
    "explanation": [
        "`tokio::sync::mpsc::channel(capacity)` creates a multi-producer, single-consumer queue with a fixed number of slots. The capacity must be at least 1; zero panics. `Sender` can be cloned for many producers; there is one `Receiver`. `send(value).await` takes a free slot, or waits until the consumer frees one. `try_send(value)` never waits: it returns `TrySendError::Full(value)` or `TrySendError::Closed(value)` and hands the value back. That is the point of a bounded queue: memory is capped at `capacity` messages, and a fast producer is slowed to the consumer's pace instead of building a backlog.",
        "`mpsc::unbounded_channel()` also exists. Its `send` never waits, which is fine when the producer is naturally limited (for example, one message per user action), and dangerous when the producer is simply faster than the consumer: the queue then grows until memory runs out, and every message waits longer than the one before it.",
        "You can observe occupancy from the sender side. `capacity()` is the number of free slots right now, and `max_capacity()` is the bound you chose, so `max_capacity() - capacity()` is the number of occupied slots. A slot taken with `reserve()` counts as occupied before any message is written into it. On the receiver side, `len()` counts the messages in the buffer.",
        "A channel can end in two ways. When every `Sender` has been dropped, `recv` returns the remaining buffered messages and then `None`. When the consumer calls `Receiver::close()`, every later `send` returns `Err(SendError(value))` and `try_send` returns `Closed(value)`, but messages already in the buffer can still be received; `recv` returns `None` once they are drained. Dropping the `Receiver` is different again: the buffered messages are dropped with it. Close and drain means \"stopped\"; drop means \"lost\".",
        "This gives a precise contract for the rest of the course. A message is accepted when its `send` returned `Ok`: it is in the queue, and the consumer is now responsible for it. A send that returned `Err` was refused, and the producer still holds the value to retry, log or report. The final lab asserts exactly this: every accepted message is processed once, and a refused one is never counted.",
        "The lab has two TODOs. `queued` computes occupied slots from the sender. `close_and_drain` closes the receiver and then receives until `None`. The scenario fills a queue of 3, gets `Full` for the fourth message, frees a slot, closes, drains `[2, 3, 4]` and checks that the next send is refused. The drain runs as a task with a 100-turn watchdog, because the scenario's sender stays alive: a drain that forgets `close` fails with a message instead of waiting forever.",
        "Terminal practice: `cargo run` shows the occupancy after each send; `cargo test close` runs only the closing test; `grep -n \"try_send\" src/main.rs` lists every place that refuses to wait.",
    ],
    "example": """use tokio::runtime::Builder;
use tokio::sync::mpsc;

fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let (tx, mut rx) = mpsc::channel::<&str>(2);
        tx.send("a").await.unwrap();
        tx.send("b").await.unwrap();
        assert!(tx.try_send("c").is_err()); // full: 2 of 2 used
        assert_eq!(tx.capacity(), 0);
        rx.close(); // stop admission; "a" and "b" stay queued
        assert!(tx.send("d").await.is_err());
        while let Some(msg) = rx.recv().await {
            println!("drained {msg}");
        }
    });
}
""",
    "example_caption": "A queue of two fills up, refuses a third message, closes, refuses a fourth, and still delivers the two it accepted.",
    "practice": """let (tx, mut rx) = mpsc::channel(4);
tx.send(1).await.unwrap();
tx.send(2).await.unwrap();
tx.send(3).await.unwrap();
rx.close();
// What does tx.send(4).await return?
// What do the next four rx.recv() calls return?""",
    "task": "Implement `queued` (occupied slots from `max_capacity` and `capacity`) and `close_and_drain` (close, then receive until `None`). Run until it prints `tokio-bounded-channel: ok`, then run `cargo test`.",
    "success": "Run shows the queue reaching 3, a `Full` refusal, the drained `[2, 3, 4]`, a refused 5, and `tokio-bounded-channel: ok`.",
    "question": "The consumer calls `rx.close()` while three messages are queued. What happens next?",
    "answers": [
        "The three queued messages are discarded",
        "Senders wait until the receiver is reopened",
        "New sends fail, and the three queued messages can still be received before `recv` returns `None`",
        "`recv` returns `None` immediately",
    ],
    "correct": 2,
    "feedback": "`close` stops admission only. Accepted messages stay in the buffer and are drained by `recv`; dropping the receiver is what would discard them.",
    "recall": [
        {"question": "How do you compute how many messages are queued from a `Sender` alone?",
         "answer": "`tx.max_capacity() - tx.capacity()`: the bound minus the free slots. Slots taken by `reserve()` count as occupied too.",
         "code": "let (tx, _rx) = mpsc::channel::<u8>(4);\ntx.try_send(1).unwrap();\nassert_eq!(tx.max_capacity() - tx.capacity(), 1);"},
        {"question": "What is the difference between closing the `Receiver` and dropping it while messages are buffered?",
         "answer": "`close()` refuses new sends but keeps buffered messages receivable, so a consumer can drain them. Dropping the receiver drops the buffered messages with it: they were accepted and are now lost."},
    ],
    "misconception": "A bounded channel only limits throughput; once it is full, extra messages are quietly dropped.",
    "correction": "A full bounded channel makes `send` wait and makes `try_send` hand the message back. Nothing is dropped unless you drop it or drop the receiver.",
    "trace": [
        ("Fill", "Three `try_send` calls succeed; `queued` reports 1, 2, 3 and the fourth gets `Full(4)` back."),
        ("Free a slot", "`recv` returns 1, `queued` drops to 2, and `try_send(4)` now succeeds."),
        ("Close", "`close_and_drain` closes the receiver and receives 2, 3 and 4, then `None`."),
        ("Refuse", "`send(5)` returns `Err` holding 5: refused, not accepted, not lost."),
    ],
    "transfer": "Change the scenario so the receiver is dropped instead of closed before draining. Predict which messages are lost and what the next `send` returns, then explain which version a shutdown should use.",
}

MEASURE_BACKPRESSURE = {
    "id": "tokio-measure-backpressure",
    "lab": True,
    "title": "Where the Producer Waits",
    "concept": "Counting Full results, peak occupancy and printed wait events",
    "minutes": 22,
    "summary": "Make backpressure visible: count how often the producer meets a full queue, record the peak occupancy, and print where the waiting happens.",
    "rule": "Measure backpressure with `try_send` first and `send().await` only on `Full`: same order and bound, but every wait is counted.",
    "explanation": [
        "Backpressure is something you can measure. When the producer is faster than the consumer and the queue is bounded, the producer must wait somewhere. The useful questions are where, how often, and how full the queue gets. A send has two outcomes: a free slot (no wait) or a full queue (wait). Trying `try_send` first and falling back to `send(item).await` only on `Full` counts exactly the waits without changing behaviour: same order, same bound, same backpressure.",
        "The lab's result surprises most people: with a queue of 2 and a slow consumer, every item after the first two counts as `Full`. That follows from the current-thread scheduler. The consumer can only run when the producer awaits something that returns `Pending`. A producer that finds a free slot never yields, so the consumer gets no turn until the producer meets a full queue and parks in `send().await`. The wait point is the hand-over point. On a multi-thread desktop runtime the consumer can run in parallel on another worker, so the same counts vary from run to run, which is why tests assert invariants (the bound, no loss, the order) rather than an exact number of waits.",
        "What to read from the numbers: the `Full` count says how often the producer was slowed. The peak occupancy (`max_capacity() - capacity()` after each send) should reach the capacity under pressure and never exceed it. A queue that is always full means the consumer is the bottleneck, and a bigger capacity only adds memory and latency without adding throughput. A queue that is almost always empty means the producer is the bottleneck. Choose the capacity to absorb bursts, not to hide a slow consumer.",
        "Waiting is only one policy for a full queue. You can reject (`try_send`, then report \"busy\" to the caller), shed load (count and drop the newest item deliberately), or keep only the latest value (a `watch` channel instead of a queue). The choice is a product decision; the code should make it explicit instead of hiding it in an unbounded queue.",
        "A printed event trace shows the waiting without a profiler. The lab prints one line each time a send had to wait (\"item 5: queue full, producer waited\"), followed by the final statistics. Reading the trace tells you where the waiting happens before you change any code.",
        "Implement `send_measured`: `try_send` first; on `Full(item)` add 1 to `stats.full` and `send(item).await`; on `Closed(item)` return `Err(SendError(item))`. After a successful send, add 1 to `stats.sent` and update `stats.peak_queued`. The assertions require all 12 items in order, at least one wait, and a peak of exactly 2.",
        "Terminal practice: `cargo run` prints the wait trace; `cargo test roomy` runs the test with a capacity of 16, where the producer never waits. Then change the capacity in `main` from 2 to 1, run again, and compare the `Full` count; restore it before completing the lesson.",
    ],
    "example": """use tokio::runtime::Builder;
use tokio::sync::mpsc::{self, error::TrySendError};

fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let (tx, mut rx) = mpsc::channel(2);
        let consumer = tokio::spawn(async move {
            let mut n = 0;
            while rx.recv().await.is_some() {
                n += 1;
            }
            n
        });
        let mut waits = 0;
        for item in 0..6 {
            match tx.try_send(item) {
                Ok(()) => {}
                Err(TrySendError::Full(item)) => {
                    waits += 1; // the queue is full: wait here
                    tx.send(item).await.unwrap();
                }
                Err(TrySendError::Closed(_)) => unreachable!(),
            }
        }
        drop(tx);
        let received = consumer.await.unwrap();
        println!("received {received}, producer waited {waits} times");
    });
}
""",
    "example_caption": "`try_send` takes free slots without waiting; each `Full` is counted before the producer parks in `send().await`.",
    "practice": """for item in 0..12 {
    match tx.try_send(item) {
        Ok(()) => {}
        Err(TrySendError::Full(item)) => {
            full += 1;
            tx.send(item).await?;
        }
        Err(TrySendError::Closed(item)) => {
            return Err(SendError(item));
        }
    }
}""",
    "task": "Implement `send_measured` as described in its comment. Run until it prints `tokio-measure-backpressure: ok`, read the wait trace above it, then run `cargo test`.",
    "success": "Run lists the items that waited, prints `Stats { sent: 12, full: 10, peak_queued: 2 }` and the success line; all three tests pass.",
    "question": "In the lab (current-thread runtime, capacity 2, slow consumer), why does almost every send after the second count as `Full`?",
    "answers": [
        "The consumer only runs when the producer waits, so the producer finds the queue full every time it comes back",
        "`try_send` always fails on a current-thread runtime",
        "A capacity of 2 allows only two sends in total",
        "The consumer drops every second message",
    ],
    "correct": 0,
    "feedback": "On one thread the producer hands the thread over only by waiting. While it is parked in `send().await` the consumer frees one slot, the producer refills it, and the queue is full again.",
    "recall": [
        {"question": "Why count waits with `try_send` first instead of timing each `send().await`?",
         "answer": "`try_send` tells you exactly whether a slot was free. Falling back to `send().await` only on `Full` keeps the same order and bound, and the count needs no clock, which this profile does not have."},
        {"question": "Your queue is full on almost every send. Will doubling its capacity make the pipeline faster?",
         "answer": "No. A queue that stays full means the consumer is the bottleneck. More capacity only holds more waiting messages, adding memory and latency; throughput changes only if the consumer gets faster or more concurrent."},
    ],
    "misconception": "A large queue capacity makes a pipeline faster.",
    "correction": "Capacity absorbs bursts. When the consumer is the bottleneck, a larger queue only stores more waiting work; measure `Full` counts and peak occupancy before resizing.",
    "trace": [
        ("Free slots", "Items 0 and 1 fit; `try_send` returns `Ok` and the producer never yields."),
        ("First wait", "Item 2 gets `Full`; `stats.full` becomes 1 and the producer parks in `send().await`."),
        ("Hand-over", "The consumer takes item 0, works three turns, and the freed slot lets item 2 in."),
        ("Steady state", "Each later item finds the queue full again, so `full` ends at 10 and `peak_queued` at 2."),
    ],
    "transfer": "Make the consumer drain with `recv_many(&mut buffer, 8)` instead of `recv`, predict how the `Full` count changes, and run it. Then name one product where rejecting with `try_send` is better than waiting.",
}

SEMAPHORE_CONCURRENCY = {
    "id": "tokio-semaphore-concurrency",
    "lab": True,
    "title": "Limit Work in Flight with a Semaphore",
    "concept": "acquire_owned before spawn, permits as RAII guards, close as an admission stop",
    "minutes": 20,
    "summary": "A bounded queue limits waiting messages; a semaphore limits how many jobs run at once. Acquire the permit before the task exists.",
    "rule": "Acquire an owned permit before spawning and move it into the task; the permit must cover the whole protected work.",
    "explanation": [
        "A bounded queue limits how many messages can wait. A semaphore limits how many jobs run at the same time. They protect different resources: queue memory on one side; database connections, open files or expensive steps on the other. `Semaphore::new(n)` holds `n` permits. `acquire().await` waits for a free permit and returns a guard that gives it back when dropped. `acquire_owned()`, called on an `Arc<Semaphore>`, returns an `OwnedSemaphorePermit` with no borrowed lifetime, so it can move into a spawned task.",
        "Where you acquire matters more than anything else. If you spawn first and acquire inside each task, only `n` jobs run at once, but all the tasks exist and wait: the semaphore limited the work, not the memory. Acquiring in the loop, before `spawn`, makes the loop itself wait. That is backpressure again: it flows from the busy jobs to the loop, and from the loop to whatever feeds it. In the final lab the worker waits for a permit before it receives the next message, so the bounded queue fills and the producer waits. That chain is what keeps the whole pipeline bounded.",
        "A permit is a guard. Hold it for the entire protected operation: dropping it early (for example `drop(permit)` as the first line of the task) lets another job start while this one is still working, and the limit is gone. Because the permit is returned on drop, early returns and errors release it automatically. `forget()` removes a permit for good and `add_permits` adds capacity.",
        "Tokio's semaphore is fair: waiters are served first in, first out. A large `acquire_many` at the head of the line holds back smaller requests behind it, and a cancelled `acquire` loses its place in the line. `close()` makes every pending and future acquire return `AcquireError`, while permits already handed out stay valid. That makes `close` a clean admission stop: the lab's `process_all` stops submitting as soon as an acquire fails.",
        "In the lab, `spawn_job` takes an `OwnedSemaphorePermit` as a parameter, so the type system forces you to acquire before a task exists. Implement `process_all`: for each item, `limit.clone().acquire_owned().await`, stop on `Err`, call `spawn_job`, then drain the set and sort the results. The assertions require the six squares, a peak of exactly 2 live jobs (so they really overlap), and both permits back afterwards.",
        "Terminal practice: `cargo test one_permit` runs the test with a single permit, where the peak must be 1; `cargo test closed` runs the admission-stop test. Change `Semaphore::new(2)` in `main` to 3 and run to see which assertion fails and why, then change it back.",
    ],
    "example": """use std::sync::Arc;
use tokio::runtime::Builder;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let limit = Arc::new(Semaphore::new(2));
        let mut jobs = JoinSet::new();
        for n in 1..=5u32 {
            // Wait for a free permit BEFORE the task exists.
            let permit = limit.clone().acquire_owned().await.unwrap();
            jobs.spawn(async move {
                let _permit = permit; // returned when the job ends
                tokio::task::yield_now().await;
                n * n
            });
        }
        let mut total = 0;
        while let Some(result) = jobs.join_next().await {
            total += result.unwrap();
        }
        let free = limit.available_permits();
        println!("total {total}, permits back: {free}");
    });
}
""",
    "example_caption": "The loop waits for one of two permits before each spawn, so at most two jobs exist at once; all permits return when the jobs end.",
    "practice": """let limit = Arc::new(Semaphore::new(4));
for job in jobs {           // 10_000 jobs
    let limit = limit.clone();
    tokio::spawn(async move {
        let _permit = limit.acquire().await.unwrap();
        run(job).await;
    });
}""",
    "task": "Implement `process_all`: acquire an owned permit before each `spawn_job`, stop when acquiring fails, then drain the `JoinSet` and return the sorted results. Run until it prints `tokio-semaphore-concurrency: ok`, then run `cargo test`.",
    "success": "Run prints the six squares, `peak alive 2` and `tokio-semaphore-concurrency: ok`; the one-permit and closed-semaphore tests pass.",
    "question": "Each of 10,000 tasks is spawned first and then acquires a permit from `Semaphore::new(4)` inside its body. What is bounded?",
    "answers": [
        "Both memory and concurrency",
        "Nothing; semaphores only work across threads",
        "Only memory",
        "Only how many tasks run the protected part at once; all 10,000 tasks still exist and wait",
    ],
    "correct": 3,
    "feedback": "The limit applies where the permit is acquired. Acquire before spawning to bound the number of tasks too, so the producer waits instead of creating waiting tasks.",
    "recall": [
        {"question": "Why does the lab's `spawn_job` take an `OwnedSemaphorePermit` parameter instead of acquiring inside the task?",
         "answer": "It forces the caller to hold a permit before the task exists, so at most `n` tasks ever exist and the submitting loop waits when all permits are taken. Acquiring inside the task would bound running work but not the number of waiting tasks."},
        {"question": "What does `Semaphore::close()` do to pending acquires and to permits already handed out?",
         "answer": "Every pending and future `acquire` returns `AcquireError`, so submission stops. Permits already held stay valid until they are dropped, so running jobs finish normally."},
    ],
    "misconception": "A semaphore anywhere in the task bounds the whole pipeline.",
    "correction": "A semaphore bounds only what happens while a permit is held. Acquire before spawning, and hold the permit for the whole protected work.",
    "trace": [
        ("Acquire", "Items 1 and 2 take both permits and are spawned; the gauge reaches 2."),
        ("Wait", "Acquiring for item 3 returns `Pending`, so the loop parks and the two jobs run."),
        ("Release", "A finished job drops its permit; the loop wakes and spawns the next item."),
        ("Drain", "After the loop, `join_next` collects all six results and both permits are free again."),
    ],
    "transfer": "Make `process_all` close the semaphore after the third item and predict the results, the peak and the number of free permits at the end. Then explain how a closed semaphore differs from a closed channel as a stop signal.",
}

CHANNEL_BATCHING = {
    "id": "tokio-channel-batching",
    "lab": True,
    "title": "Batching Messages with recv_many",
    "concept": "recv_many, a batch limit, a buffer that is appended to, and the last partial batch",
    "minutes": 18,
    "summary": "When every write costs a round trip, take everything already queued, up to a limit, and write it as one batch. `recv_many` does the waiting and the counting.",
    "rule": "Batch with `recv_many(&mut buffer, limit)`: write what it returns, clear the buffer, and stop only when it returns 0.",
    "explanation": [
        "Many destinations charge per call, not per item: a database insert, a network flush, a log write, a disk sync. A consumer that writes one message per call pays that round trip every time and falls behind a fast producer; one that writes many messages per call pays it once per batch. In the lab one store write costs two scheduler turns whether it carries one event or five.",
        "`Receiver::recv_many(&mut buffer, limit)` waits until at least one message is queued, then moves every message already queued, up to `limit`, onto the end of `buffer`, and returns how many it added. It returns 0 only when the channel is closed and empty (or when `limit` is 0). Like `recv`, it is cancel-safe: messages are either moved into your buffer or stay in the queue. It never waits to fill a batch, so the batch size follows the backlog: under light load each event is written almost at once, and under pressure batches grow to `limit`. Without timers, that is the behaviour you want.",
        "Four mistakes are common. `recv_many` appends and never replaces, so a loop that forgets `buffer.clear()` writes every earlier event again. Passing a huge limit makes a single write unbounded, which a destination may reject (a statement with too many parameters, a message above a size limit). Treating a short batch as the end of the stream stops the consumer while producers are still sending: a short batch only means the queue was empty for a moment. And writing only full batches loses the tail: when the producers finish, the last partial batch must still be written.",
        "On a desktop you would add a time bound as well: flush when the batch is full or when, say, 10 ms have passed since its first event, using `tokio::time` with `select!`. The device profile has no timers, so the lab flushes whenever the queue is momentarily empty, which `recv_many` gives you for free. Batching does not replace the bound from earlier lessons: the channel's capacity still caps memory, and batching only changes how quickly the consumer drains it.",
        "In the lab a producer sends 23 events into a queue of 8 and pauses for six turns after every seventh. Implement `write_batches`. A correct solution stores the 23 events in order in 7 writes of sizes `[5, 2, 5, 2, 5, 2, 2]`: full batches while a backlog exists, short ones after each pause. The assertions require every event exactly once and in order, no batch above 5, and fewer than half as many writes as events. A watchdog reports a writer that never stops.",
        "Terminal practice: `cargo run` prints the batch sizes; `cargo test backlog` runs the test in which ten queued events become batches of 4, 4 and 2. Change `LIMIT` to 1 and run: one write per event, and the round-trip assertion fails; restore it.",
    ],
    "example": """use tokio::runtime::Builder;
use tokio::sync::mpsc;

fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let (tx, mut rx) = mpsc::channel(16);
        for event in 0..7u32 {
            tx.send(event).await.unwrap();
        }
        drop(tx); // closed: recv_many returns 0 once the queue is drained
        let mut buffer = Vec::with_capacity(3);
        while rx.recv_many(&mut buffer, 3).await > 0 {
            println!("write {buffer:?}"); // one round trip per batch
            buffer.clear(); // recv_many appends: start the next batch empty
        }
    });
}
""",
    "example_caption": "Seven queued events become three writes of at most three; the short last batch is still written, and `clear` keeps batches apart.",
    "practice": """let mut rows = Vec::new();
loop {
    let n = rx.recv_many(&mut rows, 100).await;
    if n < 100 {
        break; // nothing more to come?
    }
    db.insert_all(&rows).await?;
}""",
    "task": "Implement `write_batches`: loop on `recv_many` with the given limit, write each batch with `store.write`, clear the buffer, and stop when it returns 0. Run until it prints `tokio-channel-batching: ok`, then run `cargo test`.",
    "success": "Run prints `23 events in 7 writes, sizes [5, 2, 5, 2, 5, 2, 2]` and `tokio-channel-batching: ok writes=7`; all three tests pass.",
    "question": "`rx.recv_many(&mut buffer, 5).await` returns 2. What do you know?",
    "answers": [
        "The channel is closed and those were the last two messages",
        "Two messages were queued when it ran; more may still arrive, so keep receiving",
        "Three messages were lost",
        "The next call will wait until five messages are queued",
    ],
    "correct": 1,
    "feedback": "`recv_many` waits only for the first message, then takes what is already queued. A short batch means the queue was briefly empty; only 0 means closed and drained.",
    "recall": [
        {"question": "What does `recv_many` do with the buffer you pass in, and which bug follows from it?",
         "answer": "It appends the received messages and returns how many it added. If you do not `clear()` the buffer after writing a batch, the next write repeats every earlier event."},
        {"question": "Without timers, when does a `recv_many` batcher write a batch smaller than its limit, and why is that useful?",
         "answer": "Whenever fewer messages are queued than the limit. Under light load each event is written almost at once, and under pressure batches grow to the limit with fewer round trips. On a desktop you would add a flush deadline with `tokio::time`."},
    ],
    "misconception": "A batch smaller than the limit means the stream has ended.",
    "correction": "It means the queue was empty for a moment. Only `recv_many` returning 0 means the channel is closed and drained.",
    "trace": [
        ("Burst", "Events 0 to 6 arrive faster than the store writes, so a backlog builds in the queue."),
        ("Full batch", "`recv_many` moves five queued events at once; one write stores `[0, 1, 2, 3, 4]`."),
        ("Short batch", "The producer pauses; only 5 and 6 are queued, so the next write carries two events."),
        ("Close", "The producer ends, the last short batch is written, and `recv_many` returns 0: 23 events in 7 writes."),
    ],
    "transfer": "Your store accepts at most 100 rows per insert and you can afford 10 ms of delay. Sketch the desktop version with `tokio::time::interval` and `select!`, and say what the device version does instead when the queue is empty.",
}

LESSONS = [BOUNDED_CHANNEL, MEASURE_BACKPRESSURE, SEMAPHORE_CONCURRENCY, CHANNEL_BATCHING]
