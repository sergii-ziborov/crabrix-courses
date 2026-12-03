//! Crabrix check for `tokio-semaphore-concurrency` (cargo-harness-v1).
//! Runs after the learner's `main` and calls the lab's own items.
use super::*;
use ::std::sync::Arc;
use ::std::sync::atomic::Ordering;
use ::tokio::runtime::Builder;
use ::tokio::sync::Semaphore;
use ::tokio::task::yield_now;

/// Runs the learner's `process_all` as a task and watches it every scheduler turn.
/// Returns (results, peak jobs alive, permits available afterwards).
async fn observed(items: Vec<u32>, permits: usize, close_first: bool) -> (Vec<u32>, usize, usize) {
    let limit = Arc::new(Semaphore::new(permits));
    if close_first {
        limit.close();
    }
    let gauge = Arc::new(Gauge::default());
    let task = ::tokio::spawn(process_all(items, limit.clone(), gauge.clone()));
    let mut turns = 0;
    while !task.is_finished() {
        let alive = gauge.alive.load(Ordering::SeqCst);
        ::std::assert!(
            alive <= permits,
            "crabrix check: {alive} jobs exist with only {permits} permits: acquire a permit before spawning"
        );
        turns += 1;
        ::std::assert!(
            turns < 2_000,
            "crabrix check: process_all was still running after 2000 scheduler turns"
        );
        yield_now().await;
    }
    let results = match task.await {
        Ok(results) => results,
        Err(error) => ::std::panic!("crabrix check: process_all did not complete: {error}"),
    };
    (
        results,
        gauge.peak.load(Ordering::SeqCst),
        limit.available_permits(),
    )
}

pub fn run() {
    let gauge = Gauge::default();
    gauge.enter();
    gauge.enter();
    gauge.exit();
    ::std::assert!(
        gauge.alive.load(Ordering::SeqCst) == 1 && gauge.peak.load(Ordering::SeqCst) == 2,
        "crabrix check: Gauge must count the jobs alive and their peak"
    );

    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        let (results, peak, permits) = observed((1..=6).collect(), 2, false).await;
        ::std::assert_eq!(
            results,
            [1, 4, 9, 16, 25, 36],
            "crabrix check: process_all must return every square, sorted"
        );
        ::std::assert_eq!(
            peak, 2,
            "crabrix check: with 2 permits exactly two jobs must overlap"
        );
        ::std::assert_eq!(
            permits, 2,
            "crabrix check: every permit must come back when the jobs end"
        );

        let (results, peak, permits) = observed(::std::vec![3, 1, 2], 1, false).await;
        ::std::assert!(
            results == [1, 4, 9] && peak == 1 && permits == 1,
            "crabrix check: with one permit the jobs must run one at a time, got {results:?} with peak {peak}"
        );

        let (results, peak, _) = observed(::std::vec![1, 2, 3], 2, true).await;
        ::std::assert!(
            results.is_empty() && peak == 0,
            "crabrix check: a closed semaphore must stop admission before any job is spawned"
        );

        let (results, peak, permits) = observed(::std::vec![2, 2], 8, false).await;
        ::std::assert!(
            results == [4, 4] && peak == 2 && permits == 8,
            "crabrix check: more permits than jobs must still run each job once"
        );
    });
    println!("tokio-semaphore-concurrency: verified");
}
