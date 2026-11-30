//! Lab: the producer is faster than the consumer. Measure where it waits.
//! Run: cargo run    Tests: cargo test
use tokio::runtime::Builder;
use tokio::sync::mpsc::{
    self,
    error::{SendError, TrySendError},
};
use tokio::task::yield_now;

#[derive(Debug, Default)]
struct Stats {
    sent: usize,
    full: usize,
    peak_queued: usize,
}

/// TODO: send one item and record what happened.
/// 1. Try `try_send` first. Ok means there was a free slot.
/// 2. On `Full(item)`: count it in `stats.full`, then wait with
///    `send(item).await`. That await is where backpressure happens.
/// 3. On `Closed(item)`: return `Err(SendError(item))`.
/// After a successful send, count it and update `stats.peak_queued`
/// with `max_capacity() - capacity()`.
async fn send_measured(
    tx: &mpsc::Sender<u32>,
    item: u32,
    stats: &mut Stats,
) -> Result<(), SendError<u32>> {
    todo!(
        "send {item} on a queue with {} free slots, update {stats:?}",
        tx.capacity()
    )
}

/// Slow consumer: three scheduler turns of work per item.
async fn consume(mut rx: mpsc::Receiver<u32>) -> Vec<u32> {
    let mut seen = Vec::new();
    while let Some(item) = rx.recv().await {
        for _ in 0..3 {
            yield_now().await;
        }
        seen.push(item);
    }
    seen
}

async fn scenario(capacity: usize, items: u32) -> (Stats, Vec<u32>) {
    let (tx, rx) = mpsc::channel(capacity);
    let consumer = tokio::spawn(consume(rx));
    let mut stats = Stats::default();
    for item in 0..items {
        let waits_before = stats.full;
        send_measured(&tx, item, &mut stats)
            .await
            .expect("consumer is alive");
        if stats.full > waits_before {
            println!("item {item}: queue full, producer waited");
        }
    }
    drop(tx);
    (stats, consumer.await.unwrap())
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let (stats, seen) = runtime.block_on(scenario(2, 12));
    println!("{stats:?}");
    assert_eq!(
        seen,
        (0..12).collect::<Vec<_>>(),
        "nothing lost or reordered"
    );
    assert_eq!(stats.sent, 12);
    assert!(
        stats.full > 0,
        "a slow consumer must make the producer wait"
    );
    assert_eq!(
        stats.peak_queued, 2,
        "the queue never holds more than capacity"
    );
    println!("tokio-measure-backpressure: ok full={}", stats.full);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runtime() -> tokio::runtime::Runtime {
        Builder::new_current_thread().build().unwrap()
    }

    #[test]
    fn a_roomy_queue_never_waits() {
        let (stats, seen) = runtime().block_on(scenario(16, 10));
        assert_eq!(stats.full, 0);
        assert_eq!(stats.peak_queued, 10);
        assert_eq!(seen.len(), 10);
    }

    #[test]
    fn a_tight_queue_waits_and_stays_bounded() {
        let (stats, seen) = runtime().block_on(scenario(1, 6));
        assert!(stats.full > 0);
        assert_eq!(stats.peak_queued, 1);
        assert_eq!(seen, [0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn closed_queue_returns_the_item() {
        runtime().block_on(async {
            let (tx, rx) = mpsc::channel(1);
            drop(rx);
            let mut stats = Stats::default();
            let error = send_measured(&tx, 7, &mut stats).await.unwrap_err();
            assert_eq!(error.0, 7);
            assert_eq!(stats.sent, 0);
        });
    }
}
