//! Crabrix check for `tokio-task-handles` (cargo-harness-v1).
//! Runs after the learner's `main` and calls the lab's own items.
use super::*;
use ::std::future::{Future, pending, poll_fn};
use ::std::task::Poll;
use ::tokio::runtime::Builder;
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

/// The check's own job: `turns` scheduler turns, then `value`.
async fn after(turns: u32, value: u32) -> u32 {
    for _ in 0..turns {
        yield_now().await;
    }
    value
}

pub fn run() {
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        let mut set = JoinSet::new();
        for (value, turns) in [(10, 4), (11, 0), (12, 2), (13, 1), (14, 6)] {
            set.spawn(after(turns, value));
        }
        for _ in 0..2 {
            set.spawn(pending::<u32>()).abort();
        }
        let (finished, cancelled) = bounded(1_000, "drain", drain(set)).await;
        ::std::assert_eq!(
            finished,
            [11, 13, 12, 10, 14],
            "crabrix check: drain must return every Ok value in the order the tasks finished"
        );
        ::std::assert_eq!(
            cancelled, 2,
            "crabrix check: drain must count every aborted task as cancelled"
        );

        let (finished, cancelled) = bounded(100, "drain of an empty set", drain(JoinSet::new())).await;
        ::std::assert!(
            finished.is_empty() && cancelled == 0,
            "crabrix check: an empty set must drain to no values and no cancellations"
        );

        let mut set = JoinSet::new();
        for _ in 0..3 {
            set.spawn(pending::<u32>()).abort();
        }
        let (finished, cancelled) = bounded(100, "drain of aborted tasks", drain(set)).await;
        ::std::assert!(
            finished.is_empty() && cancelled == 3,
            "crabrix check: three aborted tasks must give no values and 3 cancellations, got {finished:?} and {cancelled}"
        );
    });
    println!("tokio-task-handles: verified");
}
