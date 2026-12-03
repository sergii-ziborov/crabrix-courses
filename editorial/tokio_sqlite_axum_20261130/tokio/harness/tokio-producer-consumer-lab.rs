//! Crabrix check for `tokio-producer-consumer-lab` (cargo-harness-v1).
//! Runs after the learner's `main` and calls the lab's own items.
use super::*;
use ::std::future::{Future, poll_fn};
use ::std::sync::Arc;
use ::std::task::Poll;
use ::tokio::runtime::Builder;
use ::tokio::sync::{Semaphore, mpsc, watch};
use ::tokio::task::{JoinError, JoinSet, yield_now};

/// Polls `future` once per scheduler turn; fails the check after `turns` turns.
async fn bounded<F: Future>(turns: u32, what: &str, future: F) -> F::Output {
    let mut future = ::std::pin::pin!(future);
    for _ in 0..turns {
        if let Poll::Ready(output) = poll_fn(|cx| Poll::Ready(future.as_mut().poll(cx))).await {
            return output;
        }
        yield_now().await;
    }
    ::std::panic!("crabrix check: {what} was still waiting after {turns} scheduler turns")
}

fn joined<T>(result: Result<T, JoinError>, what: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => ::std::panic!("crabrix check: {what} did not complete: {error}"),
    }
}

/// The check's own slow consumer (three turns per item). After `stop_after`
/// items it raises `stop`; after `close_after` items it closes the queue and
/// drains it. Returns every item it received.
async fn consumer(
    mut rx: mpsc::Receiver<u32>,
    stop: watch::Sender<bool>,
    stop_after: usize,
    close_after: usize,
) -> Vec<u32> {
    let mut received = Vec::new();
    while let Some(item) = rx.recv().await {
        received.push(item);
        if received.len() == stop_after {
            let _ = stop.send(true);
        }
        if received.len() == close_after {
            rx.close();
        }
        for _ in 0..3 {
            yield_now().await;
        }
    }
    received
}

/// The learner's `produce` against the check's consumer.
async fn produced(stop_after: usize, close_after: usize) -> (ProducerReport, Vec<u32>) {
    let (tx, rx) = mpsc::channel(2);
    let (stop, stop_rx) = watch::channel(false);
    let consumer = ::tokio::spawn(consumer(rx, stop, stop_after, close_after));
    let report = bounded(5_000, "produce", produce(tx, stop_rx)).await;
    let received = joined(
        bounded(1_000, "the consumer", consumer).await,
        "the consumer",
    );
    (report, received)
}

pub fn run() {
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        let (tx, _rx) = mpsc::channel(8);
        let (_stop, stop_rx) = watch::channel(true);
        let report = bounded(100, "produce after stop", produce(tx, stop_rx)).await;
        ::std::assert!(
            report.accepted.is_empty() && report.refused.is_none(),
            "crabrix check: a producer that is already told to stop must offer nothing"
        );

        let (tx, rx) = mpsc::channel(2);
        drop(rx);
        let (_stop, stop_rx) = watch::channel(false);
        let report = bounded(100, "produce into a closed queue", produce(tx, stop_rx)).await;
        ::std::assert!(
            report.accepted.is_empty() && report.refused == Some(0),
            "crabrix check: a closed queue must refuse the first item, and a refused item is never accepted"
        );

        let (report, received) = produced(usize::MAX, usize::MAX).await;
        ::std::assert!(
            report.accepted == (0..40).collect::<Vec<u32>>() && received == report.accepted,
            "crabrix check: without a stop every one of the 40 items must be accepted and delivered"
        );
        ::std::assert!(
            report.full > 0 && report.refused.is_none(),
            "crabrix check: a slow consumer must make the producer wait on a full queue, and count it"
        );

        let (report, received) = produced(10, usize::MAX).await;
        ::std::assert!(
            (10..40).contains(&report.accepted.len()) && received == report.accepted,
            "crabrix check: a stop must end admission mid-stream; accepted {} items",
            report.accepted.len()
        );

        let (report, received) = produced(usize::MAX, 5).await;
        ::std::assert_eq!(
            received, report.accepted,
            "crabrix check: accepted must hold exactly the items the queue took: a refused send is not accepted"
        );
        ::std::assert_eq!(
            report.refused,
            Some(report.accepted.len() as u32),
            "crabrix check: the item the closed queue refused must be recorded in refused"
        );

        // shutdown: a producer is still alive, one job is in flight, three items queued.
        let (tx, mut rx) = mpsc::channel(4);
        for item in [7, 8, 9] {
            tx.try_send(item).unwrap();
        }
        let limit = Arc::new(Semaphore::new(2));
        let mut jobs = JoinSet::new();
        spawn_job(&mut jobs, limit.clone().try_acquire_owned().unwrap(), 6);
        let mut report = WorkerReport::default();
        bounded(
            1_000,
            "shutdown with a producer still alive (is the queue closed first?)",
            shutdown(&mut rx, &mut jobs, &limit, &mut report),
        )
        .await;
        let mut processed = report.processed.clone();
        processed.sort_unstable();
        ::std::assert_eq!(
            processed,
            [6, 7, 8, 9],
            "crabrix check: shutdown must finish the job in flight and every queued item"
        );
        ::std::assert_eq!(
            report.drained, 3,
            "crabrix check: shutdown must count the 3 drained items"
        );
        ::std::assert!(
            tx.try_send(10).is_err(),
            "crabrix check: shutdown must close the queue"
        );
        ::std::assert!(
            jobs.is_empty() && limit.available_permits() == 2,
            "crabrix check: after shutdown no job may be left and every permit must be back"
        );

        // The whole pipeline.
        let (producer, worker) = bounded(100_000, "the pipeline", super::run()).await;
        let mut processed = worker.processed.clone();
        processed.sort_unstable();
        ::std::assert_eq!(
            processed, producer.accepted,
            "crabrix check: the pipeline must process every accepted item exactly once"
        );
        ::std::assert!(
            producer.full > 0 && (12..40).contains(&producer.accepted.len()),
            "crabrix check: the pipeline must wait on a full queue and stop mid-stream"
        );
        ::std::assert_eq!(
            worker.peak_in_flight, 2,
            "crabrix check: concurrency must stay at the limit of 2 jobs"
        );
    });
    println!("tokio-producer-consumer-lab: verified");
}
