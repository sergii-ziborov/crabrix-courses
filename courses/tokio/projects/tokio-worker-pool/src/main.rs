//! Lab: three workers share one job queue (fan-out) and report into one
//! result queue (fan-in). All three must work, and collection must end.
//! Run: cargo run    Tests: cargo test
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::runtime::Builder;
use tokio::sync::{Mutex, mpsc};
use tokio::task::{JoinHandle, JoinSet, yield_now};

const WORKERS: usize = 3;
const JOBS: u32 = 12;

/// Counts workers that are busy with a job right now, and the peak.
#[derive(Default)]
struct Busy {
    now: AtomicUsize,
    peak: AtomicUsize,
}

#[derive(Debug, PartialEq)]
struct Done {
    worker: usize,
    job: u32,
    square: u32,
}

/// A job takes `job % 3 + 1` turns.
async fn process(job: u32, busy: &Busy) -> u32 {
    let now = busy.now.fetch_add(1, Ordering::SeqCst) + 1;
    busy.peak.fetch_max(now, Ordering::SeqCst);
    for _ in 0..job % 3 + 1 {
        yield_now().await;
    }
    busy.now.fetch_sub(1, Ordering::SeqCst);
    job * job
}

/// TODO: loop: take the next job from the shared queue (lock the mutex,
/// `recv().await`, and let the guard go BEFORE processing), stop when the
/// queue returns `None`, run `process(job, &busy).await`, send
/// `Done { worker: id, job, square }` to `results`, and count the job.
/// Return the count.
async fn worker(
    id: usize,
    jobs: Arc<Mutex<mpsc::Receiver<u32>>>,
    results: mpsc::Sender<Done>,
    busy: Arc<Busy>,
) -> usize {
    todo!(
        "worker {id}: {} queue handles, results open: {}, busy now {}",
        Arc::strong_count(&jobs),
        !results.is_closed(),
        busy.now.load(Ordering::SeqCst)
    )
}

/// TODO: build the pool.
/// 1. A job channel of 4 whose receiver is shared as
///    `Arc<Mutex<mpsc::Receiver<u32>>>`, and a result channel of 4.
/// 2. Spawn `workers` workers into a `JoinSet`, each with clones.
/// 3. Spawn a feeder task that sends every job and then ends.
/// 4. Receive results until `recv` returns `None`, then await the feeder
///    and collect each worker's count with `join_next`.
/// Collection ends only when every result `Sender` is gone.
async fn run_pool(jobs: Vec<u32>, workers: usize, busy: Arc<Busy>) -> (Vec<Done>, Vec<usize>) {
    let _ = worker;
    todo!(
        "{} jobs, {workers} workers, peak so far {}",
        jobs.len(),
        busy.peak.load(Ordering::SeqCst)
    )
}

async fn finished_within<T>(handle: &JoinHandle<T>, turns: usize) -> bool {
    for _ in 0..turns {
        if handle.is_finished() {
            return true;
        }
        yield_now().await;
    }
    handle.is_finished()
}

async fn scenario() -> (Vec<Done>, Vec<usize>, usize) {
    let busy = Arc::new(Busy::default());
    let pool = tokio::spawn(run_pool((0..JOBS).collect(), WORKERS, busy.clone()));
    assert!(
        finished_within(&pool, 500).await,
        "the pool never finished: is a result Sender still alive?"
    );
    let (results, counts) = pool.await.unwrap();
    (results, counts, busy.peak.load(Ordering::SeqCst))
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let (results, counts, peak) = runtime.block_on(scenario());
    let mut jobs: Vec<u32> = results.iter().map(|d| d.job).collect();
    jobs.sort_unstable();
    println!(
        "{} results, jobs per worker {counts:?}, peak busy {peak}",
        results.len()
    );
    assert_eq!(
        jobs,
        (0..JOBS).collect::<Vec<_>>(),
        "every job exactly once"
    );
    assert!(results.iter().all(|d| d.square == d.job * d.job));
    assert_eq!(counts.iter().sum::<usize>(), JOBS as usize);
    assert!(counts.iter().all(|&c| c > 0), "a worker never got a job");
    assert_eq!(peak, WORKERS, "all workers should be busy at once");
    println!("tokio-worker-pool: ok peak_busy={peak}");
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
    fn all_jobs_come_back_and_all_workers_help() {
        let (results, counts, peak) = block_on(scenario());
        assert_eq!(results.len(), JOBS as usize);
        assert_eq!((counts.len(), peak), (WORKERS, WORKERS));
    }

    #[test]
    fn one_worker_does_everything_in_order() {
        let busy = Arc::new(Busy::default());
        let (results, counts) = block_on(run_pool(vec![3, 1, 2], 1, busy));
        let jobs: Vec<u32> = results.iter().map(|d| d.job).collect();
        assert_eq!((jobs, counts), (vec![3, 1, 2], vec![3]));
    }

    #[test]
    fn no_jobs_still_ends() {
        let (results, counts) = block_on(run_pool(vec![], 2, Arc::new(Busy::default())));
        assert!(results.is_empty());
        assert_eq!(counts, [0, 0]);
    }
}
