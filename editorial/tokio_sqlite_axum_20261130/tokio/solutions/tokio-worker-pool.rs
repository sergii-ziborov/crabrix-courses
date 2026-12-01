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

/// Take one job at a time from the shared queue: lock, `recv`, and drop
/// the guard before processing, so the other workers can take the next
/// job meanwhile. Send each result, and return how many jobs you did.
async fn worker(
    id: usize,
    jobs: Arc<Mutex<mpsc::Receiver<u32>>>,
    results: mpsc::Sender<Done>,
    busy: Arc<Busy>,
) -> usize {
    let mut count = 0;
    loop {
        let next = jobs.lock().await.recv().await;
        let Some(job) = next else {
            return count;
        };
        let square = process(job, &busy).await;
        count += 1;
        if results
            .send(Done {
                worker: id,
                job,
                square,
            })
            .await
            .is_err()
        {
            return count;
        }
    }
}

/// Start the workers, feed them, collect every result, join the workers.
/// Collection ends when every result `Sender` is gone, so drop the
/// original after handing out the clones.
async fn run_pool(jobs: Vec<u32>, workers: usize, busy: Arc<Busy>) -> (Vec<Done>, Vec<usize>) {
    let (job_tx, job_rx) = mpsc::channel(4);
    let job_rx = Arc::new(Mutex::new(job_rx));
    let (result_tx, mut result_rx) = mpsc::channel(4);
    let mut pool = JoinSet::new();
    for id in 0..workers {
        pool.spawn(worker(id, job_rx.clone(), result_tx.clone(), busy.clone()));
    }
    drop(result_tx);
    let feeder = tokio::spawn(async move {
        for job in jobs {
            job_tx.send(job).await.unwrap();
        }
    });
    let mut results = Vec::new();
    while let Some(done) = result_rx.recv().await {
        results.push(done);
    }
    feeder.await.unwrap();
    let mut counts = Vec::new();
    while let Some(count) = pool.join_next().await {
        counts.push(count.unwrap());
    }
    (results, counts)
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
