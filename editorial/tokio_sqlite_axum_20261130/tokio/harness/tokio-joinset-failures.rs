//! Crabrix check for `tokio-joinset-failures` (cargo-harness-v1).
//! Runs after the learner's `main` and calls the lab's own items.
use super::*;
use ::std::collections::HashMap;
use ::std::future::{Future, poll_fn};
use ::std::sync::Arc;
use ::std::sync::atomic::{AtomicUsize, Ordering};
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

/// The check's own fetch: `turns` turns, then `outcome`; counts fetches that ran to the end.
async fn fetch_after(
    turns: u32,
    outcome: Result<u32, FetchError>,
    finished: Arc<AtomicUsize>,
) -> Result<u32, FetchError> {
    for _ in 0..turns {
        yield_now().await;
    }
    finished.fetch_add(1, Ordering::SeqCst);
    outcome
}

/// Spawns `plan` into a JoinSet, names each task by its id and runs the learner's
/// `gather`. Returns the report and how many fetches ran to the end.
async fn gathered(plan: &[(&'static str, u32, Result<u32, FetchError>)]) -> (Report, usize) {
    let finished = Arc::new(AtomicUsize::new(0));
    let mut set = JoinSet::new();
    let mut names = HashMap::new();
    for (name, turns, outcome) in plan.iter().cloned() {
        let handle = set.spawn(fetch_after(turns, outcome, finished.clone()));
        names.insert(handle.id(), name);
    }
    let report = bounded(1_000, "gather", gather(set, names)).await;
    // A fetch that was not aborted would run to the end in these turns.
    for _ in 0..20 {
        yield_now().await;
    }
    (report, finished.load(Ordering::SeqCst))
}

pub fn run() {
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        let (report, finished) = gathered(&[
            ("users", 1, Ok(10)),
            ("orders", 4, Ok(20)),
            ("billing", 2, Err(FetchError::Unavailable)),
            ("search", 6, Ok(30)),
            ("audit", 8, Ok(40)),
        ])
        .await;
        ::std::assert_eq!(
            report.values,
            [("users", 10)],
            "crabrix check: only values that arrived before the first error belong in the report"
        );
        ::std::assert!(
            ::std::matches!(report.failed, Some(("billing", FetchError::Unavailable))),
            "crabrix check: the first error must be reported with the name of its task"
        );
        ::std::assert_eq!(
            report.cancelled,
            ["audit", "orders", "search"],
            "crabrix check: every aborted fetch must be reported as cancelled, sorted by name"
        );
        ::std::assert_eq!(
            finished,
            2,
            "crabrix check: the first error must abort the fetches still running"
        );

        let (report, finished) =
            gathered(&[("slow", 3, Ok(1)), ("fast", 0, Ok(2)), ("middle", 1, Ok(3))]).await;
        ::std::assert_eq!(
            report.values,
            [("fast", 2), ("middle", 3), ("slow", 1)],
            "crabrix check: without errors every value must arrive in completion order"
        );
        ::std::assert!(
            report.failed.is_none() && report.cancelled.is_empty() && finished == 3,
            "crabrix check: without errors nothing may be failed or cancelled"
        );

        let (report, finished) = gathered(&[
            ("a", 1, Err(FetchError::Unavailable)),
            ("b", 3, Err(FetchError::Unavailable)),
            ("c", 0, Ok(5)),
            ("d", 5, Ok(6)),
        ])
        .await;
        ::std::assert!(
            ::std::matches!(report.failed, Some(("a", FetchError::Unavailable))),
            "crabrix check: only the first error may be reported"
        );
        ::std::assert_eq!(
            report.values,
            [("c", 5)],
            "crabrix check: values after the first error must not be collected"
        );
        ::std::assert_eq!(
            report.cancelled,
            ["b", "d"],
            "crabrix check: tasks aborted by the first error must be reported as cancelled"
        );
        ::std::assert_eq!(
            finished,
            2,
            "crabrix check: tasks aborted by the first error must not run to the end"
        );

        let (report, _) =
            gathered(&[("a", 0, Ok(1)), ("b", 2, Err(FetchError::Unavailable))]).await;
        ::std::assert!(
            report.values == [("a", 1)]
                && ::std::matches!(report.failed, Some(("b", FetchError::Unavailable)))
                && report.cancelled.is_empty(),
            "crabrix check: a failure after every other fetch finished cancels nothing"
        );
    });
    println!("tokio-joinset-failures: verified");
}
