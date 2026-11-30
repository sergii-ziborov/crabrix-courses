//! Lab: a long loop with no `.await` freezes every other task on a
//! current-thread runtime. Make the work cooperative.
//! Run: cargo run    Tests: cargo test
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use tokio::runtime::Builder;
use tokio::task::yield_now;

const ITEMS: u64 = 40_000;
const CHUNK: usize = 2_000;

fn mix(acc: u64, value: u64) -> u64 {
    acc.wrapping_mul(31).wrapping_add(value)
}

/// Blocking: one poll runs the whole loop. Nothing else can run.
async fn checksum_blocking(data: &[u64]) -> u64 {
    data.iter().fold(0, |acc, &v| mix(acc, v))
}

/// The same checksum, yielding after every `chunk` items so other tasks
/// on this thread get scheduler turns between chunks.
async fn checksum_cooperatively(data: &[u64], chunk: usize) -> u64 {
    let mut acc = 0;
    for part in data.chunks(chunk) {
        acc = part.iter().fold(acc, |acc, &v| mix(acc, v));
        yield_now().await;
    }
    acc
}

/// Ticks once per scheduler turn until told to stop.
async fn heartbeat(ticks: Arc<AtomicUsize>, stop: Arc<AtomicBool>) {
    while !stop.load(Ordering::SeqCst) {
        ticks.fetch_add(1, Ordering::SeqCst);
        yield_now().await;
    }
}

/// Runs the work next to a heartbeat; returns (checksum, ticks during work).
async fn measure(cooperative: bool) -> (u64, usize) {
    let ticks = Arc::new(AtomicUsize::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let beat = tokio::spawn(heartbeat(ticks.clone(), stop.clone()));
    yield_now().await; // let the heartbeat start
    let data: Vec<u64> = (0..ITEMS).collect();
    let before = ticks.load(Ordering::SeqCst);
    let sum = if cooperative {
        checksum_cooperatively(&data, CHUNK).await
    } else {
        checksum_blocking(&data).await
    };
    let during = ticks.load(Ordering::SeqCst) - before;
    stop.store(true, Ordering::SeqCst);
    beat.await.unwrap();
    (sum, during)
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let (expected, frozen) = runtime.block_on(measure(false));
    println!("blocking:    heartbeat ticks during work = {frozen}");
    let (sum, ticks) = runtime.block_on(measure(true));
    println!("cooperative: heartbeat ticks during work = {ticks}");
    assert_eq!(frozen, 0, "a loop without await starves the heartbeat");
    assert_eq!(sum, expected, "yielding must not change the result");
    assert!(ticks >= 19, "the heartbeat should run between chunks");
    println!("tokio-blocking-in-async: ok ticks={ticks}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(future)
    }

    #[test]
    fn cooperative_checksum_matches_the_blocking_one() {
        let data: Vec<u64> = (0..1_000).collect();
        let expected = block_on(checksum_blocking(&data));
        assert_eq!(block_on(checksum_cooperatively(&data, 7)), expected);
    }

    #[test]
    fn empty_input_has_checksum_zero() {
        assert_eq!(block_on(checksum_cooperatively(&[], 4)), 0);
    }

    #[test]
    fn heartbeat_keeps_running_during_cooperative_work() {
        assert!(block_on(measure(true)).1 >= 19);
    }
}
