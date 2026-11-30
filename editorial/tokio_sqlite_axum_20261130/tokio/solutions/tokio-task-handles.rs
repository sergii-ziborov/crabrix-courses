//! Lab: own tasks with JoinSet and tell finished work from cancelled work.
//! Run: cargo run    Tests: cargo test
use tokio::runtime::Builder;
use tokio::task::{JoinSet, yield_now};

/// A job that needs `rounds` scheduler turns before it returns `id`.
async fn job(id: u32, rounds: u32) -> u32 {
    for _ in 0..rounds {
        yield_now().await;
    }
    id
}

/// Drain the set with `join_next`: `Ok` values in arrival order, plus
/// the number of tasks whose `JoinError` is a cancellation.
async fn drain(mut set: JoinSet<u32>) -> (Vec<u32>, usize) {
    let mut finished = Vec::new();
    let mut cancelled = 0;
    while let Some(result) = set.join_next().await {
        match result {
            Ok(value) => finished.push(value),
            Err(error) if error.is_cancelled() => cancelled += 1,
            Err(error) => std::panic::resume_unwind(error.into_panic()),
        }
    }
    (finished, cancelled)
}

async fn scenario() -> (Vec<u32>, usize) {
    // One plain JoinHandle: awaiting it gives Result<T, JoinError>.
    let single = tokio::spawn(job(9, 1));
    assert_eq!(single.await.unwrap(), 9);

    let mut set = JoinSet::new();
    for (id, rounds) in [(0, 3), (1, 0), (2, 2), (3, 1)] {
        set.spawn(job(id, rounds));
    }
    // This task would never finish; its AbortHandle cancels it.
    let stuck = set.spawn(std::future::pending::<u32>());
    stuck.abort();
    drain(set).await
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let (finished, cancelled) = runtime.block_on(scenario());
    println!("completion order: {finished:?}, cancelled: {cancelled}");
    assert_eq!(
        finished,
        [1, 3, 2, 0],
        "join_next yields in completion order"
    );
    assert_eq!(cancelled, 1, "the aborted task is reported, not lost");
    println!("tokio-task-handles: ok");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    fn runtime() -> tokio::runtime::Runtime {
        Builder::new_current_thread().build().unwrap()
    }

    #[test]
    fn drain_reports_completion_order_and_cancellation() {
        assert_eq!(runtime().block_on(scenario()), (vec![1, 3, 2, 0], 1));
    }

    #[test]
    fn empty_set_drains_to_nothing() {
        assert_eq!(runtime().block_on(drain(JoinSet::new())), (vec![], 0));
    }

    #[test]
    fn dropping_a_join_handle_detaches_the_task() {
        let ran = Arc::new(AtomicBool::new(false));
        let flag = ran.clone();
        runtime().block_on(async move {
            drop(tokio::spawn(
                async move { flag.store(true, Ordering::SeqCst) },
            ));
            yield_now().await;
        });
        assert!(ran.load(Ordering::SeqCst));
    }

    #[test]
    fn dropping_a_join_set_aborts_its_tasks() {
        let ran = Arc::new(AtomicBool::new(false));
        let flag = ran.clone();
        runtime().block_on(async move {
            let mut set = JoinSet::new();
            set.spawn(async move { flag.store(true, Ordering::SeqCst) });
            drop(set);
            yield_now().await;
        });
        assert!(!ran.load(Ordering::SeqCst));
    }
}
