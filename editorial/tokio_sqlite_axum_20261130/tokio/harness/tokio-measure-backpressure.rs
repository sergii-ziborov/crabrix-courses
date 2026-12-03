//! Crabrix check for `tokio-measure-backpressure` (cargo-harness-v1).
//! Runs after the learner's `main` and calls the lab's own items.
use super::*;
use ::std::future::{Future, poll_fn};
use ::std::task::Poll;
use ::tokio::runtime::Builder;
use ::tokio::sync::mpsc::{self, error::SendError};
use ::tokio::task::yield_now;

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

/// The check's own slow consumer: three scheduler turns per item.
async fn slow_consumer(mut rx: mpsc::Receiver<u32>) -> Vec<u32> {
    let mut seen = Vec::new();
    while let Some(item) = rx.recv().await {
        for _ in 0..3 {
            yield_now().await;
        }
        seen.push(item);
    }
    seen
}

/// Sends `items` with the learner's `send_measured` while measuring, independently,
/// how often the queue was full before a send and how full it got.
/// Returns (stats, full, peak, delivered).
async fn measured(capacity: usize, items: u32) -> (Stats, usize, usize, Vec<u32>) {
    let (tx, rx) = mpsc::channel(capacity);
    let consumer = ::tokio::spawn(slow_consumer(rx));
    let mut stats = Stats::default();
    let (mut full, mut peak) = (0, 0);
    for item in 0..items {
        if tx.capacity() == 0 {
            full += 1;
        }
        let sent = bounded(1_000, "send_measured", send_measured(&tx, item, &mut stats)).await;
        ::std::assert!(
            sent.is_ok(),
            "crabrix check: send_measured failed while the consumer was alive"
        );
        peak = peak.max(tx.max_capacity() - tx.capacity());
    }
    drop(tx);
    let seen = match bounded(10_000, "the consumer", consumer).await {
        Ok(seen) => seen,
        Err(error) => ::std::panic!("crabrix check: the consumer did not complete: {error}"),
    };
    (stats, full, peak, seen)
}

pub fn run() {
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        let (stats, full, peak, seen) = measured(2, 12).await;
        ::std::assert_eq!(
            seen,
            (0..12).collect::<Vec<u32>>(),
            "crabrix check: every item must arrive once, in order"
        );
        ::std::assert_eq!(
            stats.sent, 12,
            "crabrix check: stats.sent must count every successful send"
        );
        ::std::assert!(
            full > 0 && stats.full == full,
            "crabrix check: stats.full is {} but the queue was full before {full} sends",
            stats.full
        );
        ::std::assert!(
            peak == 2 && stats.peak_queued == peak,
            "crabrix check: stats.peak_queued is {} but the queue held at most {peak} items",
            stats.peak_queued
        );

        let (stats, full, peak, seen) = measured(16, 10).await;
        ::std::assert!(
            full == 0 && stats.full == 0 && stats.sent == 10 && seen.len() == 10,
            "crabrix check: a roomy queue never waits, so stats.full must stay 0"
        );
        ::std::assert_eq!(
            stats.peak_queued, peak,
            "crabrix check: stats.peak_queued must be the largest number of queued items"
        );

        let (stats, full, peak, seen) = measured(1, 6).await;
        ::std::assert!(
            stats.full == full && stats.peak_queued == peak && peak == 1 && seen == [0, 1, 2, 3, 4, 5],
            "crabrix check: a queue of 1 must count every wait and never hold more than 1 item"
        );

        let (tx, rx) = mpsc::channel(1);
        drop(rx);
        let mut stats = Stats::default();
        let result = bounded(100, "send_measured on a closed queue", send_measured(&tx, 7, &mut stats)).await;
        ::std::assert!(
            ::std::matches!(result, Err(SendError(7))) && stats.sent == 0,
            "crabrix check: a closed queue must hand the item back as Err(SendError(item)) and count no send"
        );
    });
    println!("tokio-measure-backpressure: verified");
}
