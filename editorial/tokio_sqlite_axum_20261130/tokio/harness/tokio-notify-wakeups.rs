//! Crabrix check for `tokio-notify-wakeups` (cargo-harness-v1).
//! Runs after the learner's `main` and calls the lab's own items.
use super::*;
use ::std::future::{Future, poll_fn};
use ::std::sync::Arc;
use ::std::task::Poll;
use ::tokio::runtime::Builder;
use ::tokio::task::{JoinError, yield_now};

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

/// The check's own worker: takes jobs with the learner's `next_job` until `None`.
async fn collect(jobs: Arc<Jobs>) -> Vec<u32> {
    let mut done = Vec::new();
    while let Some(job) = jobs.next_job().await {
        yield_now().await;
        done.push(job);
    }
    done
}

pub fn run() {
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        let jobs = Jobs::default();
        jobs.close();
        ::std::assert!(
            bounded(50, "next_job on a closed, empty list", jobs.next_job())
                .await
                .is_none(),
            "crabrix check: a closed, empty list must return None at once"
        );

        let jobs = Jobs::default();
        jobs.submit(7);
        jobs.submit(8);
        jobs.close();
        let first = bounded(50, "next_job with two jobs queued", jobs.next_job()).await;
        let second = bounded(
            50,
            "next_job with one job left (one wake-up can stand for several jobs)",
            jobs.next_job(),
        )
        .await;
        let third = bounded(50, "next_job after the last job", jobs.next_job()).await;
        ::std::assert!(
            first == Some(7) && second == Some(8) && third.is_none(),
            "crabrix check: a closed list must still hand out 7 and 8, then None; got {first:?}, {second:?}, {third:?}"
        );

        // A burst before the worker exists, then jobs for an idle worker.
        let jobs = Arc::new(Jobs::default());
        for job in 1..=3 {
            jobs.submit(job);
        }
        let worker = ::tokio::spawn(collect(jobs.clone()));
        for _ in 0..10 {
            yield_now().await;
        }
        jobs.submit(4);
        yield_now().await;
        jobs.submit(5);
        jobs.submit(6);
        jobs.close();
        let done = joined(
            bounded(200, "the worker (was a wake-up lost?)", worker).await,
            "the worker",
        );
        ::std::assert_eq!(
            done,
            [1, 2, 3, 4, 5, 6],
            "crabrix check: every submitted job must run exactly once, in order"
        );

        // A worker that already waits must be woken by submit.
        let jobs = Arc::new(Jobs::default());
        let worker = ::tokio::spawn(collect(jobs.clone()));
        for _ in 0..5 {
            yield_now().await;
        }
        jobs.submit(9);
        for _ in 0..5 {
            yield_now().await;
        }
        ::std::assert!(
            jobs.queue.lock().unwrap().is_empty(),
            "crabrix check: a waiting worker was not woken by submit"
        );
        jobs.close();
        let done = joined(bounded(100, "the worker after close", worker).await, "the worker");
        ::std::assert_eq!(
            done,
            [9],
            "crabrix check: the waiting worker must take the job it was woken for"
        );
    });
    println!("tokio-notify-wakeups: verified");
}
