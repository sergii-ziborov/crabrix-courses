"""Unit 5: broadcast fan-out, a worker pool, and retries within a budget."""

BROADCAST_FANOUT = {
    "id": "tokio-broadcast-fanout",
    "lab": True,
    "title": "Fan-out with broadcast and Lagging Receivers",
    "concept": "One sender, many receivers, a shared ring buffer, Lagged(n), and late subscribers",
    "minutes": 20,
    "summary": "A `broadcast` channel gives every subscriber its own copy of every message, as long as it keeps up. A slow subscriber gets `Lagged(n)` and must account for the gap.",
    "rule": "A broadcast sender never waits: treat `Lagged(n)` as a counted gap and keep receiving; only `Closed` ends a subscriber.",
    "explanation": [
        "`broadcast::channel(capacity)` returns a `Sender` and a first `Receiver`; `tx.subscribe()` creates more receivers, and senders can be cloned. Every receiver gets every value sent after it subscribed, so the value type must be `Clone`. Typical uses: price ticks, chat rooms, cache invalidations, configuration-change events. Compare the other channels: with `mpsc` each message goes to exactly one consumer; with `watch` receivers see only the latest value.",
        "The buffer is one ring of `capacity` slots shared by all receivers, and `send` never waits. When the ring is full, the oldest value is overwritten even if a slow receiver has not read it yet. So a broadcast channel gives no backpressure: the fastest producer is never slowed by the slowest subscriber. `send` returns `Err` only when no receiver exists at all, and `receiver_count()` tells you how many there are.",
        "A receiver that fell behind gets `Err(RecvError::Lagged(n))` from its next `recv`: `n` values it will never see. Tokio documents that its cursor then moves to the oldest value still retained, so the following `recv` returns that value. A lag is not the end: the receiver is still subscribed. `Err(RecvError::Closed)` means every sender is gone and the buffer is drained. The common loop `while let Ok(event) = rx.recv().await` treats both errors alike and silently stops a slow subscriber at its first lag.",
        "What to do with a lag depends on what the messages mean. For ticks or metrics, count the gap and continue. For cache invalidations, a gap means you may have missed a change, so clear the whole cache or reload the state from its source. If one consumer must see every message, broadcast is the wrong tool for it: give it its own bounded `mpsc` queue. Size the capacity for the longest pause a subscriber may take.",
        "`subscribe()` starts at the next value sent; values already in the buffer are not delivered to the new receiver. When a new subscriber needs the current state as well, pair the broadcast with a snapshot (a `watch` channel, or a read of the shared state) taken right after subscribing. `Receiver::resubscribe()` creates another receiver that starts at the newest position.",
        "In the lab one publisher sends 12 ticks into a buffer of 4 and yields after every second one. A fast subscriber does no work, a slow one spends three turns per tick, and a late one subscribes after three turns. Implement `consume`. The fast subscriber must receive all 12, the slow one must lag and still finish with tick 11, its received and skipped counts must add up to 12, and the late one must start mid-stream.",
        "Terminal practice: `cargo run` prints what each subscriber saw; `cargo test behind_the_buffer` runs the test with a buffer of 2 and five ticks. Change the capacity in `scenario` from 4 to 16 and run: the slow subscriber no longer lags and the lag assertion fails; restore it.",
    ],
    "example": """use tokio::runtime::Builder;
use tokio::sync::broadcast::{self, error::RecvError};

fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let (tx, mut slow) = broadcast::channel(2);
        let mut fast = tx.subscribe();
        for tick in 1..=4 {
            tx.send(tick).unwrap(); // never waits, even when full
            assert_eq!(fast.recv().await.unwrap(), tick);
        }
        drop(tx);
        loop {
            match slow.recv().await {
                Ok(tick) => println!("slow got {tick}"),
                Err(RecvError::Lagged(n)) => println!("slow skipped {n}"),
                Err(RecvError::Closed) => break,
            }
        }
    });
}
""",
    "example_caption": "The fast receiver reads each tick as it is sent; the slow one finds two ticks overwritten, gets `Lagged(2)`, and continues with 3 and 4.",
    "practice": """let mut rx = invalidations.subscribe();
tokio::spawn(async move {
    while let Ok(key) = rx.recv().await {
        cache.remove(&key);
        cache.reload(&key).await;
    }
});""",
    "task": "Implement `consume`: push received ticks and spend `work` turns on each, add `n` to `skipped` on `Lagged(n)` and keep going, and return on `Closed`. Run until it prints `tokio-broadcast-fanout: ok`, then run `cargo test`.",
    "success": "Run prints all 12 ticks for the fast subscriber, `[0, 4, 8, 9, 10, 11]` with 6 skipped for the slow one, ticks from 8 for the late one, and `tokio-broadcast-fanout: ok skipped=6`.",
    "question": "A subscriber's `recv` returns `Err(RecvError::Lagged(3))`. What is true?",
    "answers": [
        "Three values were overwritten before it read them; it is still subscribed, and the next `recv` returns the oldest value still buffered",
        "The channel is closed, so the subscriber should stop",
        "The sender waited three times for this subscriber",
        "The next three values will be delivered twice",
    ],
    "correct": 0,
    "feedback": "`Lagged` reports a gap, not an end. The sender never waits for slow receivers; only `Closed` means every sender is gone.",
    "recall": [
        {"question": "Why does a broadcast channel give no backpressure, and what does a slow subscriber see instead?",
         "answer": "`send` never waits: a full ring buffer overwrites its oldest value. A subscriber that fell behind gets `Err(Lagged(n))` with the number it missed, then continues from the oldest value still buffered."},
        {"question": "What does a receiver created with `subscribe()` after ten sends receive?",
         "answer": "Only values sent after it subscribed; earlier values still in the buffer are not delivered to it. When a new subscriber also needs the current state, pair the broadcast with a snapshot such as a `watch` channel."},
    ],
    "misconception": "`while let Ok(event) = rx.recv().await` processes a broadcast stream until it ends.",
    "correction": "That loop also stops at the first `Lagged`. Match `Lagged(n)` separately, account for the gap, and stop only on `Closed`.",
    "trace": [
        ("Publish", "The publisher sends two ticks per turn into a four-slot ring and never waits."),
        ("Fast", "The fast subscriber reads each pair as it arrives and receives all 12 ticks."),
        ("Lag", "The slow one spends three turns per tick; when it returns, older ticks are gone: `Lagged(3)`, then it continues at 4."),
        ("Account", "It ends with `[0, 4, 8, 9, 10, 11]` and 6 skipped: 6 plus 6 is 12, nothing unexplained."),
    ],
    "transfer": "Turn the slow subscriber into a cache that must never serve stale entries. Decide what it should do on `Lagged(n)` instead of counting, and when you would give it its own `mpsc` queue instead.",
}

WORKER_POOL = {
    "id": "tokio-worker-pool",
    "lab": True,
    "title": "A Worker Pool: Fan-out and Fan-in",
    "concept": "One job queue shared through a Mutex, cloned result senders, a JoinSet of workers, and the sender that ends collection",
    "minutes": 24,
    "summary": "Several workers take jobs from one queue and send results to one collector. Lock the queue only to receive, and drop your own result sender so collection can end.",
    "rule": "Hold the shared receiver's lock only for `recv`, and drop the original result `Sender` once every worker has its clone.",
    "explanation": [
        "Fan-out: several workers take jobs from one queue, and each job goes to exactly one worker (unlike broadcast). An `mpsc::Receiver` cannot be cloned, so share it as `Arc<tokio::sync::Mutex<mpsc::Receiver<Job>>>`: a worker locks, awaits `recv`, and lets the guard go. Tokio's mutex is needed because the guard is held across `recv().await`, and its FIFO order hands jobs to idle workers fairly. Long-lived workers fit when each one holds something expensive (a connection, a large buffer, a parser); when every job can simply be its own task, the semaphore pattern from earlier in the course is enough.",
        "The scope of the lock decides everything. `let job = jobs.lock().await.recv().await;` drops the guard at the end of the statement, so another worker can receive while this one processes. `let mut rx = jobs.lock().await;` followed by a loop that processes while `rx` is alive keeps the lock during the work: the other workers wait for it, and the pool runs one job at a time. Nothing fails and nothing warns; only a measurement such as the peak number of busy workers shows it.",
        "Fan-in: every worker sends into a clone of one result `Sender`, and the collector loops on `recv` until it returns `None`, which happens only when every `Sender` has been dropped. The original `Sender`, still held by the function that created the workers, counts too. If it stays alive, collection never ends: the stuck-task bug from the debugging lesson, in a new place. Drop it right after handing out the clones. The workers end when the job queue returns `None` (its sender is dropped once the jobs are sent), and their result senders go with them.",
        "Two more details keep the pool correct. A `JoinSet` owns the workers: join them after collecting, to get each worker's count and to see failures; dropping the set would abort them. And the jobs are sent from a separate feeder task. If the same code first sent all jobs and only then collected results, a full job queue and a full result queue could wait on each other: the workers block sending results nobody collects, and the sender blocks on a job queue nobody drains.",
        "The lab runs 12 jobs on 3 workers; job `n` takes `n % 3 + 1` turns. Implement `worker` and `run_pool`. The assertions require every job exactly once with the right square, per-worker counts that add up to 12, every worker doing at least one job, and all three workers busy at the same moment. A watchdog reports a pool that never finishes.",
        "Terminal practice: `cargo test one_worker` runs a pool with one worker, which must keep the job order; `cargo test no_jobs` checks that an empty pool still ends. Then delete your `drop` of the original result sender, run, read the watchdog message, and restore it.",
    ],
    "example": """use std::sync::Arc;
use tokio::runtime::Builder;
use tokio::sync::{Mutex, mpsc};
use tokio::task::{JoinSet, yield_now};

fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let (job_tx, job_rx) = mpsc::channel::<u32>(8);
        let job_rx = Arc::new(Mutex::new(job_rx));
        let (done_tx, mut done_rx) = mpsc::channel(8);
        let mut workers = JoinSet::new();
        for id in 0..2 {
            let (jobs, done) = (job_rx.clone(), done_tx.clone());
            workers.spawn(async move {
                loop {
                    let job = jobs.lock().await.recv().await; // guard dropped here
                    let Some(job) = job else { break };
                    yield_now().await; // the work, without the lock
                    done.send((id, job * 10)).await.unwrap();
                }
            });
        }
        drop(done_tx); // only the workers' clones remain
        for job in 1..=4 {
            job_tx.send(job).await.unwrap();
        }
        drop(job_tx); // workers see None once the queue is empty
        let mut total = 0;
        while let Some((_, value)) = done_rx.recv().await {
            total += value;
        }
        while workers.join_next().await.is_some() {}
        println!("collected {total} from 2 workers");
    });
}
""",
    "example_caption": "Two workers share one receiver behind a mutex and send into clones of one result sender; collection ends once the original is dropped.",
    "practice": """async fn worker(
    jobs: Arc<Mutex<Receiver<Job>>>,
    out: Sender<Done>,
) {
    let mut rx = jobs.lock().await;
    while let Some(job) = rx.recv().await {
        let done = process(job).await;
        out.send(done).await.unwrap();
    }
}""",
    "task": "Implement `worker` (lock only to receive, process, send the result, count) and `run_pool` (channels, workers in a `JoinSet`, a feeder task, collection until `None`, then join). Run until it prints `tokio-worker-pool: ok`, then run `cargo test`.",
    "success": "Run prints `12 results`, the jobs per worker, `peak busy 3` and `tokio-worker-pool: ok peak_busy=3`; all three tests pass.",
    "question": "Three workers run the practice `worker`. How many jobs are processed at the same time?",
    "answers": [
        "Three, one per worker",
        "It depends on the channel's capacity",
        "None: the pool deadlocks at once",
        "One: the first worker keeps the lock for its whole loop, so the others never reach `recv`",
    ],
    "correct": 3,
    "feedback": "The guard lives as long as `rx`, across every `process(job).await`. Lock inside the loop, receive, and let the guard drop before processing.",
    "recall": [
        {"question": "Why does a fan-in collector wait forever when the function that spawned the workers keeps its result `Sender`?",
         "answer": "`recv` returns `None` only after every `Sender` is dropped. The workers drop their clones when they finish, but the original still exists, so the collector waits for a message nobody will send. Drop it after handing out the clones."},
        {"question": "How do several workers share one `mpsc::Receiver`, and how long should each one hold it?",
         "answer": "Wrap it in `Arc<tokio::sync::Mutex<...>>`. Each worker locks, awaits `recv` and drops the guard in the same statement, so the next worker can receive while this one processes.",
         "code": "let job = jobs.lock().await.recv().await;\nlet Some(job) = job else { return };\nprocess(job).await; // lock already released"},
    ],
    "misconception": "A pool of three workers always processes three jobs at once.",
    "correction": "Workers overlap only if none of them holds the shared receiver's lock while working. Measure the peak number of busy workers; a lock held across processing turns the pool into one worker.",
    "trace": [
        ("Start", "Three workers start, and the original result sender is dropped, so only the workers' clones remain."),
        ("Fan-out", "Each worker locks, receives one job and releases the lock; all three are busy at once."),
        ("Fan-in", "Finished jobs go into the result queue, and the collector receives them in completion order."),
        ("End", "The feeder finishes, the workers see `None` and drop their senders, and the collector's `recv` returns `None`: 12 results."),
    ],
    "transfer": "Make one job in twelve fail. Decide whether the worker should send an error result, stop, or retry, and how `run_pool` reports which jobs failed without losing the results of the others.",
}

RETRY_BUDGET = {
    "id": "tokio-retry-budget",
    "lab": True,
    "title": "Retries with an Attempt Budget",
    "concept": "Transient and fatal failures, an attempt cap per call, a shared retry budget, and back-off counted in turns",
    "minutes": 22,
    "summary": "Retry only what can succeed next time, cap the attempts of each call, and cap retries across all calls, so an outage does not turn into a retry storm.",
    "rule": "Retry only transient failures, at most N attempts per call, and only while a shared budget still has a permit.",
    "explanation": [
        "Retries hide short failures (a dropped connection, a busy server), but every retry is extra load on a dependency that may already be struggling. Three rules come first. Classify failures: retry transient ones such as timeouts, connection resets or \"overloaded\", and never retry fatal ones such as invalid input, not found, permission denied or a bug, which fail the same way every time. Cap the attempts of each call. And retry only idempotent operations: repeating a payment whose outcome you do not know can charge twice.",
        "A cap per call does not bound the total. During an outage every caller uses all of its attempts, so with three attempts per call the dependency receives three times its normal traffic exactly when it can least cope. A retry budget caps retries across all calls. In the lab it is a `Semaphore` whose permits are retry tokens: `try_acquire()` takes one without waiting, and `forget()` spends it so it never returns. With no token left, a call gives up after its current attempt. Production clients use the same idea with a budget that successful calls refill; gRPC's retry throttling is one example.",
        "Back off between attempts. Retrying at once hits the same overloaded server again, so wait before each retry, doubling the delay, and add random jitter so that many callers do not retry in lockstep. On a desktop that is `tokio::time::sleep` with a growing duration, plus `tokio::time::timeout` around the whole call as an overall deadline. The device profile has no timers, so the lab counts back-off in scheduler turns (1, 2, 4); the structure is identical and only the unit differs.",
        "Where the pieces live: in an Axum service that calls another service, the attempt cap and the back-off belong to the client wrapper, and the budget is shared by every handler task, for example as an `Arc<Semaphore>` in the application state. Return an error that says what happened, like the lab's `GaveUp { attempts }`, so the handler can answer 503 and the logs show how hard the client tried.",
        "Implement `call_with_retry`. The first scenario makes six calls in a row against a scripted service with a budget of four retries and expects `[Ok(1), Fatal, GaveUp { attempts: 3 }, Ok(4), GaveUp { attempts: 1 }, Ok(6)]` with 10 attempts in total. The second scenario is an outage: six concurrent callers, every attempt fails, and a budget of three; it expects 9 attempts instead of the 18 that three attempts per call would allow.",
        "Terminal practice: `cargo test fatal` runs the test that a fatal failure is never retried and spends no budget; `cargo test budget` checks that an empty budget means one attempt per call. `grep -n \"forget\" src/main.rs` shows where a retry token is spent.",
    ],
    "example": """use tokio::runtime::Builder;
use tokio::sync::Semaphore;
use tokio::task::yield_now;

fn main() {
    let rt = Builder::new_current_thread().build().unwrap();
    rt.block_on(async {
        let budget = Semaphore::new(2); // two retries shared by all calls
        let mut attempts = 0;
        for call in 1..=3 {
            let mut tries = 0;
            loop {
                tries += 1;
                attempts += 1;
                yield_now().await; // the attempt fails: the dependency is down
                if tries == 3 {
                    break; // the cap per call
                }
                let Ok(token) = budget.try_acquire() else { break };
                token.forget(); // spent, never returned
            }
            println!("call {call}: {tries} attempt(s)");
        }
        let left = budget.available_permits();
        println!("{attempts} attempts in total, {left} retries left");
    });
}
""",
    "example_caption": "Every attempt fails; the first call spends both retry tokens, so the next two give up after one attempt: 5 attempts instead of 9.",
    "practice": """for attempt in 1..=5 {
    match payments.charge(&card, amount).await {
        Ok(receipt) => return Ok(receipt),
        Err(_) => continue, // try again
    }
}""",
    "task": "Implement `call_with_retry`: return values at once, return `Fatal` without retrying, give up after `MAX_ATTEMPTS` attempts or when the budget has no permit, and otherwise spend a permit, back off and retry. Run until it prints `tokio-retry-budget: ok`, then run `cargo test`.",
    "success": "Run prints the six expected results with 10 attempts, `outage: 6 callers made 9 attempts` and `tokio-retry-budget: ok attempts=10 outage=9`; all three tests pass.",
    "question": "A dependency is down. 1,000 requests arrive and each call allows 3 attempts. Without a retry budget, how many attempts reach the dependency?",
    "answers": [
        "1,000",
        "3,000: every call uses all of its attempts, tripling the load on a failing service",
        "3",
        "It depends on the back-off delay",
    ],
    "correct": 1,
    "feedback": "A cap per call bounds each call, not the total. Back-off spreads the attempts over time but does not reduce them; a shared budget does.",
    "recall": [
        {"question": "Which failures should a client retry, and which never?",
         "answer": "Retry transient failures that may succeed next time: timeouts, connection resets, overload. Never retry fatal ones (invalid input, not found, permission denied), and never blindly repeat an operation that is not idempotent, such as a payment whose outcome is unknown."},
        {"question": "How does the lab spend one retry from a shared budget without waiting?",
         "answer": "`try_acquire()` returns a permit at once or an error when none is left; `forget()` consumes the permit so it never returns to the semaphore.",
         "code": "let Ok(token) = budget.try_acquire() else {\n    return Err(CallError::GaveUp { attempts });\n};\ntoken.forget();"},
    ],
    "misconception": "More retries always make a client more reliable.",
    "correction": "During an outage, retries multiply the load on the failing dependency. Cap attempts per call, share a retry budget, and back off between attempts.",
    "trace": [
        ("Classify", "Call 2 meets `Fatal` and returns at once: one attempt, no token spent."),
        ("Cap", "Call 3 fails three times and gives up with `GaveUp { attempts: 3 }`, spending two tokens."),
        ("Budget empty", "After call 4's retry no token is left, so call 5 gives up after its first failure."),
        ("Outage", "Six concurrent callers fail; only three retries exist in total: 9 attempts instead of 18."),
    ],
    "transfer": "Refill the budget: return one token for every five successful calls, never above the starting size. Rework the mixed scenario on paper and say which results change.",
}

LESSONS = [BROADCAST_FANOUT, WORKER_POOL, RETRY_BUDGET]
