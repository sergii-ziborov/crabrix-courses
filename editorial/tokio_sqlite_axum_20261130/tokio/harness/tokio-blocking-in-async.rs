//! Crabrix check for `tokio-blocking-in-async` (cargo-harness-v1).
//! Runs after the learner's `main` and calls the lab's own items.
use super::*;
use ::std::future::{Future, poll_fn};
use ::std::sync::Arc;
use ::std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use ::std::task::Poll;
use ::tokio::runtime::Builder;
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

/// The checksum the lesson defines, computed by the check itself.
fn checksum(data: &[u64]) -> u64 {
    data.iter()
        .fold(0, |acc: u64, &v| acc.wrapping_mul(31).wrapping_add(v))
}

/// Runs the learner's `checksum_cooperatively` next to the check's own heartbeat.
/// Returns the checksum and the heartbeat ticks while it ran.
async fn with_heartbeat(data: &[u64], chunk: usize) -> (u64, usize) {
    let ticks = Arc::new(AtomicUsize::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let beat = {
        let (ticks, stop) = (ticks.clone(), stop.clone());
        ::tokio::spawn(async move {
            while !stop.load(Ordering::SeqCst) {
                ticks.fetch_add(1, Ordering::SeqCst);
                yield_now().await;
            }
        })
    };
    yield_now().await;
    let before = ticks.load(Ordering::SeqCst);
    let sum = bounded(
        100_000,
        "checksum_cooperatively",
        checksum_cooperatively(data, chunk),
    )
    .await;
    let during = ticks.load(Ordering::SeqCst) - before;
    stop.store(true, Ordering::SeqCst);
    let _ = bounded(10, "the heartbeat", beat).await;
    (sum, during)
}

pub fn run() {
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        let data: Vec<u64> = (0..40_000).collect();
        let (sum, ticks) = with_heartbeat(&data, 2_000).await;
        ::std::assert_eq!(
            sum,
            checksum(&data),
            "crabrix check: yielding must not change the checksum"
        );
        ::std::assert!(
            ticks >= 19,
            "crabrix check: the heartbeat ran {ticks} times during 20 chunks: yield after every chunk"
        );

        let data: Vec<u64> = (0..1_000).map(|n| n * 7 + 3).collect();
        let (sum, ticks) = with_heartbeat(&data, 7).await;
        ::std::assert!(
            sum == checksum(&data) && ticks >= 142,
            "crabrix check: 143 chunks of 7 must give the same checksum and let the heartbeat run between them"
        );

        let (sum, _) = with_heartbeat(&[5, 6], 100).await;
        ::std::assert_eq!(
            sum,
            checksum(&[5, 6]),
            "crabrix check: a chunk larger than the data must still give the checksum"
        );
        let (sum, _) = with_heartbeat(&[], 4).await;
        ::std::assert_eq!(sum, 0, "crabrix check: empty input has checksum 0");
    });
    println!("tokio-blocking-in-async: verified");
}
