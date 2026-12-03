//! Crabrix check for `tokio-worker-pool` (cargo-harness-v1).
//! Runs after the learner's `main` and calls the lab's own items.
use super::*;
use ::std::future::{Future, poll_fn};
use ::std::sync::Arc;
use ::std::sync::atomic::Ordering;
use ::std::task::Poll;
use ::tokio::runtime::Builder;
use ::tokio::sync::{Mutex, mpsc};
use ::tokio::task::{JoinSet, yield_now};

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

pub fn run() {
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        let busy = Arc::new(Busy::default());
        let (results, counts) = bounded(
            2_000,
            "run_pool (is a result Sender still alive?)",
            run_pool((0..12).collect(), 3, busy.clone()),
        )
        .await;
        let mut jobs: Vec<u32> = results.iter().map(|done| done.job).collect();
        jobs.sort_unstable();
        ::std::assert_eq!(
            jobs,
            (0..12).collect::<Vec<u32>>(),
            "crabrix check: every job must come back exactly once"
        );
        ::std::assert!(
            results.iter().all(|done| done.square == done.job * done.job),
            "crabrix check: every result must carry the square of its job"
        );
        let mut per_worker: Vec<usize> = (0..3)
            .map(|id| results.iter().filter(|done| done.worker == id).count())
            .collect();
        let mut returned = counts.clone();
        per_worker.sort_unstable();
        returned.sort_unstable();
        ::std::assert!(
            counts.len() == 3 && per_worker == returned,
            "crabrix check: each of the 3 workers must return how many jobs it did, got {counts:?}"
        );
        ::std::assert!(
            counts.iter().all(|&count| count > 0),
            "crabrix check: a worker never got a job"
        );
        ::std::assert_eq!(
            busy.peak.load(Ordering::SeqCst),
            3,
            "crabrix check: all three workers must be busy at the same time"
        );

        let (results, counts) = bounded(
            500,
            "run_pool with one worker",
            run_pool(::std::vec![3, 1, 2], 1, Arc::new(Busy::default())),
        )
        .await;
        let jobs: Vec<u32> = results.iter().map(|done| done.job).collect();
        ::std::assert!(
            jobs == [3, 1, 2] && counts == [3],
            "crabrix check: one worker must do every job in queue order, got {jobs:?} and {counts:?}"
        );

        let (results, counts) = bounded(
            200,
            "run_pool with no jobs",
            run_pool(Vec::new(), 2, Arc::new(Busy::default())),
        )
        .await;
        ::std::assert!(
            results.is_empty() && counts == [0, 0],
            "crabrix check: a pool without jobs must still end, with two workers that did 0 jobs"
        );

        // The learner's worker on the check's own queues.
        let (job_tx, job_rx) = mpsc::channel(8);
        let job_rx = Arc::new(Mutex::new(job_rx));
        let (result_tx, mut result_rx) = mpsc::channel(8);
        let busy = Arc::new(Busy::default());
        let mut pool = JoinSet::new();
        for id in 0..2 {
            pool.spawn(worker(id, job_rx.clone(), result_tx.clone(), busy.clone()));
        }
        drop(result_tx);
        for job in [4, 5, 6, 7] {
            job_tx.try_send(job).unwrap();
        }
        drop(job_tx);
        let mut seen = Vec::new();
        while let Some(done) = bounded(500, "results from two workers", result_rx.recv()).await {
            seen.push(done.job);
        }
        seen.sort_unstable();
        ::std::assert_eq!(
            seen,
            [4, 5, 6, 7],
            "crabrix check: two workers must send one result per job"
        );
        let mut total = 0;
        while let Some(count) = bounded(100, "the workers", pool.join_next()).await {
            match count {
                Ok(count) => total += count,
                Err(error) => ::std::panic!("crabrix check: a worker did not complete: {error}"),
            }
        }
        ::std::assert_eq!(
            total, 4,
            "crabrix check: worker must return how many jobs it did"
        );
        ::std::assert_eq!(
            busy.peak.load(Ordering::SeqCst),
            2,
            "crabrix check: two workers must process jobs at the same time: let the queue guard go before processing"
        );
    });
    println!("tokio-worker-pool: verified");
}
