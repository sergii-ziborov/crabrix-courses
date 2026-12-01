//! Lab: five fetches run in a JoinSet. The first error must stop the rest,
//! and the report must say which task failed and which were cancelled.
//! Run: cargo run    Tests: cargo test
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::runtime::Builder;
use tokio::task::{Id, JoinSet, yield_now};

#[derive(Debug, Clone, PartialEq)]
enum FetchError {
    Unavailable,
}

#[derive(Debug, Default, PartialEq)]
struct Report {
    values: Vec<(&'static str, u32)>,
    failed: Option<(&'static str, FetchError)>,
    cancelled: Vec<&'static str>,
}

/// A fetch that needs `turns` scheduler turns, then returns `outcome`.
/// `finished` counts fetches that ran to the end (success or error).
async fn fetch(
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

/// TODO: drain the set with `join_next_with_id` and build the report.
/// - `Ok((id, Ok(value)))`: push `(names[&id], value)` into `values`.
/// - `Ok((id, Err(error)))`: the first error goes into `failed`, then
///   call `set.abort_all()` and keep draining.
/// - `Err(error)` with `is_cancelled()`: push `names[&error.id()]` into
///   `cancelled`. Any other `Err`: `std::panic::resume_unwind(error.into_panic())`.
/// Sort `cancelled` before returning the report.
async fn gather(
    mut set: JoinSet<Result<u32, FetchError>>,
    names: HashMap<Id, &'static str>,
) -> Report {
    todo!(
        "drain {} tasks named {:?} and stop at the first error",
        set.len(),
        names.values()
    )
}

type Plan = [(&'static str, u32, Result<u32, FetchError>)];

async fn run(plan: &Plan) -> (Report, usize) {
    let finished = Arc::new(AtomicUsize::new(0));
    let mut set = JoinSet::new();
    let mut names = HashMap::new();
    for (name, turns, outcome) in plan.iter().cloned() {
        // `spawn` returns an AbortHandle; its id names the task.
        let handle = set.spawn(fetch(turns, outcome, finished.clone()));
        names.insert(handle.id(), name);
    }
    let report = gather(set, names).await;
    (report, finished.load(Ordering::SeqCst))
}

fn shards() -> Vec<(&'static str, u32, Result<u32, FetchError>)> {
    vec![
        ("users", 1, Ok(10)),
        ("orders", 4, Ok(20)),
        ("billing", 2, Err(FetchError::Unavailable)),
        ("search", 6, Ok(30)),
        ("audit", 8, Ok(40)),
    ]
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let (report, finished) = runtime.block_on(run(&shards()));
    println!("{report:?}, finished {finished}");
    assert_eq!(report.values, [("users", 10)]);
    assert_eq!(report.failed, Some(("billing", FetchError::Unavailable)));
    assert_eq!(
        report.cancelled,
        ["audit", "orders", "search"],
        "every aborted fetch is reported as cancelled"
    );
    assert_eq!(finished, 2, "aborted fetches never ran to the end");
    println!(
        "tokio-joinset-failures: ok cancelled={}",
        report.cancelled.len()
    );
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
    fn first_error_cancels_the_slower_fetches() {
        let (report, finished) = block_on(run(&shards()));
        assert_eq!(report.failed, Some(("billing", FetchError::Unavailable)));
        assert_eq!(report.cancelled.len(), 3);
        assert_eq!(finished, 2);
    }

    #[test]
    fn without_errors_every_value_arrives_in_completion_order() {
        let plan = [("slow", 3, Ok(1)), ("fast", 0, Ok(2)), ("middle", 1, Ok(3))];
        let (report, finished) = block_on(run(&plan));
        assert_eq!(report.values, [("fast", 2), ("middle", 3), ("slow", 1)]);
        assert_eq!(
            (report.failed, report.cancelled.len(), finished),
            (None, 0, 3)
        );
    }

    #[test]
    fn a_failure_after_everything_else_cancels_nothing() {
        let plan = [("a", 0, Ok(1)), ("b", 2, Err(FetchError::Unavailable))];
        let (report, _) = block_on(run(&plan));
        assert_eq!(report.values, [("a", 1)]);
        assert_eq!(report.failed, Some(("b", FetchError::Unavailable)));
        assert!(report.cancelled.is_empty());
    }
}
