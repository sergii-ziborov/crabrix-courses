//! Final lab: the producer is faster than the consumer.
//! Bound the queue, see where waiting happens, stop with `watch`, and
//! keep every message the queue accepted.
//! Run: cargo run    Tests: cargo test
use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::task::Poll;
use tokio::runtime::Builder;
use tokio::sync::mpsc::{self, error::TrySendError};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, oneshot, watch};
use tokio::task::{JoinHandle, JoinSet, yield_now};

const CAPACITY: usize = 4;
const WORKERS: usize = 2;
const OFFERED: u32 = 40;
const STOP_AFTER: usize = 12;

#[derive(Debug, Default)]
struct ProducerReport {
    accepted: Vec<u32>,
    full: usize,
    refused: Option<u32>,
}

#[derive(Debug, Default)]
struct WorkerReport {
    processed: Vec<u32>,
    drained: usize,
    peak_in_flight: usize,
}

/// TODO 1: offer items `0..OFFERED`.
/// - Before each item: if `*stop.borrow()` is true, stop admission.
/// - `try_send`; on `Full`, add 1 to `full`, then `send(item).await`.
/// - Only a send that returned `Ok` is accepted: push it to `accepted`.
/// - A send that failed (queue closed) is refused: record it in
///   `refused` and stop. Never count it as accepted.
async fn produce(tx: mpsc::Sender<u32>, stop: watch::Receiver<bool>) -> ProducerReport {
    todo!(
        "offer {OFFERED} items to a queue of {} (stop = {})",
        tx.max_capacity(),
        *stop.borrow()
    )
}

/// One unit of work: holds a permit for four scheduler turns.
fn spawn_job(jobs: &mut JoinSet<u32>, permit: OwnedSemaphorePermit, item: u32) {
    jobs.spawn(async move {
        let _permit = permit;
        for _ in 0..4 {
            yield_now().await;
        }
        item
    });
}

/// TODO 2: graceful stop, in this order:
/// 1. Close `rx` so no new message is accepted.
/// 2. Drain every queued message: acquire a permit, `spawn_job`, and add
///    1 to `report.drained` for each one.
/// 3. Wait for every job with `join_next`; push results to `processed`.
async fn shutdown(
    rx: &mut mpsc::Receiver<u32>,
    jobs: &mut JoinSet<u32>,
    limit: &Arc<Semaphore>,
    report: &mut WorkerReport,
) {
    todo!(
        "drain {} queued, finish {} jobs, {} permits free, {report:?}",
        rx.len(),
        jobs.len(),
        limit.available_permits()
    )
}

enum Event {
    Message(u32),
    Stop,
    Closed,
}

/// Stop-first wait on two cancel-safe futures (a hand-written `select!`).
async fn next_event(rx: &mut mpsc::Receiver<u32>, stop: &mut watch::Receiver<bool>) -> Event {
    if *stop.borrow_and_update() {
        return Event::Stop;
    }
    let mut changed = pin!(stop.changed());
    poll_fn(|cx| {
        if changed.as_mut().poll(cx).is_ready() {
            return Poll::Ready(Event::Stop);
        }
        match rx.poll_recv(cx) {
            Poll::Ready(Some(item)) => Poll::Ready(Event::Message(item)),
            Poll::Ready(None) => Poll::Ready(Event::Closed),
            Poll::Pending => Poll::Pending,
        }
    })
    .await
}

async fn worker(
    mut rx: mpsc::Receiver<u32>,
    mut stop: watch::Receiver<bool>,
    milestone: oneshot::Sender<()>,
) -> WorkerReport {
    let limit = Arc::new(Semaphore::new(WORKERS));
    let mut jobs = JoinSet::new();
    let mut report = WorkerReport::default();
    let mut milestone = Some(milestone);
    loop {
        while let Some(done) = jobs.try_join_next() {
            report.processed.push(done.unwrap());
        }
        if report.processed.len() >= STOP_AFTER
            && let Some(reached) = milestone.take()
        {
            let _ = reached.send(());
        }
        match next_event(&mut rx, &mut stop).await {
            Event::Message(item) => {
                // Waiting here for a permit is what fills the queue.
                let permit = limit.clone().acquire_owned().await.unwrap();
                spawn_job(&mut jobs, permit, item);
                let in_flight = WORKERS - limit.available_permits();
                report.peak_in_flight = report.peak_in_flight.max(in_flight);
            }
            Event::Stop | Event::Closed => {
                shutdown(&mut rx, &mut jobs, &limit, &mut report).await;
                return report;
            }
        }
    }
}

async fn finished_within<T>(handle: &JoinHandle<T>, turns: usize) -> bool {
    for _ in 0..turns {
        if handle.is_finished() {
            return true;
        }
        yield_now().await;
    }
    handle.is_finished()
}

async fn run() -> (ProducerReport, WorkerReport) {
    let (tx, rx) = mpsc::channel(CAPACITY);
    let (stop, stop_rx) = watch::channel(false);
    let (reached, milestone) = oneshot::channel();
    let late = tx.clone(); // another producer that outlives the stop
    let worker = tokio::spawn(worker(rx, stop_rx.clone(), reached));
    let mut producer = tokio::spawn(produce(tx, stop_rx));
    let mut milestone = milestone;
    // Wait for the milestone, or for the producer to end on its own.
    let early = poll_fn(|cx| {
        if Pin::new(&mut milestone).poll(cx).is_ready() {
            return Poll::Ready(None);
        }
        Pin::new(&mut producer).poll(cx).map(Some)
    })
    .await;
    stop.send(true).unwrap();
    let mut report = match early {
        Some(finished) => finished,
        None => producer.await,
    }
    .expect("the producer task failed");
    if late.send(1_000).await.is_ok() {
        report.accepted.push(1_000);
    }
    assert!(
        finished_within(&worker, 10_000).await,
        "worker never finished: is the queue closed and drained?"
    );
    drop(late);
    (report, worker.await.unwrap())
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let (producer, worker) = runtime.block_on(run());
    let mut processed = worker.processed.clone();
    processed.sort_unstable();
    println!(
        "accepted {} (full waits {}, refused {:?}); processed {}, drained {}, peak in flight {}",
        producer.accepted.len(),
        producer.full,
        producer.refused,
        processed.len(),
        worker.drained,
        worker.peak_in_flight
    );
    assert_eq!(
        processed, producer.accepted,
        "every accepted item, exactly once"
    );
    assert!(
        producer.full > 0,
        "the producer must have waited on a full queue"
    );
    assert!(producer.accepted.len() >= STOP_AFTER);
    assert!(
        producer.accepted.len() < OFFERED as usize,
        "stop came mid-stream"
    );
    assert_eq!(
        worker.peak_in_flight, WORKERS,
        "concurrency stays at the limit"
    );
    println!(
        "tokio-producer-consumer-lab: ok accepted={} processed={}",
        producer.accepted.len(),
        processed.len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runtime() -> tokio::runtime::Runtime {
        Builder::new_current_thread().build().unwrap()
    }

    #[test]
    fn producer_stops_admission_when_told() {
        runtime().block_on(async {
            let (tx, _rx) = mpsc::channel(8);
            let (_stop, stop_rx) = watch::channel(true);
            let report = produce(tx, stop_rx).await;
            assert!(report.accepted.is_empty());
        });
    }

    #[test]
    fn producer_never_counts_a_refused_send() {
        runtime().block_on(async {
            let (tx, rx) = mpsc::channel(2);
            drop(rx);
            let (_stop, stop_rx) = watch::channel(false);
            let report = produce(tx, stop_rx).await;
            assert!(report.accepted.is_empty());
            assert_eq!(report.refused, Some(0));
        });
    }

    #[test]
    fn shutdown_drains_queued_items_and_finishes_jobs() {
        runtime().block_on(async {
            let (tx, mut rx) = mpsc::channel(4);
            for item in [7, 8, 9] {
                tx.send(item).await.unwrap();
            }
            let limit = Arc::new(Semaphore::new(WORKERS));
            let mut jobs = JoinSet::new();
            let mut report = WorkerReport::default();
            shutdown(&mut rx, &mut jobs, &limit, &mut report).await;
            report.processed.sort_unstable();
            assert_eq!(report.processed, [7, 8, 9]);
            assert_eq!(report.drained, 3);
            assert!(tx.send(10).await.is_err(), "closed after shutdown");
        });
    }

    #[test]
    fn whole_pipeline_loses_nothing() {
        let (producer, worker) = runtime().block_on(run());
        let mut processed = worker.processed;
        processed.sort_unstable();
        assert_eq!(processed, producer.accepted);
    }
}
