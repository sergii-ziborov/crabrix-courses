//! Lab: a job list guarded by a mutex, and a Notify that wakes the worker
//! when there is something to do. No wake-up may be lost.
//! Run: cargo run    Tests: cargo test
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::runtime::Builder;
use tokio::sync::Notify;
use tokio::task::{JoinHandle, yield_now};

#[derive(Default)]
struct Jobs {
    queue: Mutex<VecDeque<u32>>,
    closed: AtomicBool,
    wake: Notify,
}

impl Jobs {
    /// TODO: add the job to the queue, then wake the worker. Pick the
    /// `Notify` method that still works when nobody is waiting yet.
    fn submit(&self, job: u32) {
        todo!(
            "submit job {job} to {} queued",
            self.queue.lock().unwrap().len()
        )
    }

    /// Refuse new work and wake the worker so it can notice.
    fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        self.wake.notify_one();
    }

    /// TODO: return the next job, or `None` once the list is closed AND
    /// empty. Wait on `self.wake.notified()` only when there is nothing to
    /// take. A wake-up can stand for several jobs, or for none.
    async fn next_job(&self) -> Option<u32> {
        todo!(
            "take a job; closed = {}",
            self.closed.load(Ordering::SeqCst)
        )
    }
}

async fn worker(jobs: Arc<Jobs>) -> Vec<u32> {
    let mut done = Vec::new();
    while let Some(job) = jobs.next_job().await {
        yield_now().await; // the work itself
        done.push(job);
    }
    done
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

async fn scenario() -> Vec<u32> {
    let jobs = Arc::new(Jobs::default());
    // A burst before the worker exists: three notify_one calls, one permit.
    for job in 1..=3 {
        jobs.submit(job);
    }
    let handle = tokio::spawn(worker(jobs.clone()));
    for _ in 0..10 {
        yield_now().await;
    }
    // The worker is idle and waiting now.
    jobs.submit(4);
    yield_now().await;
    jobs.submit(5);
    jobs.submit(6);
    jobs.close();
    assert!(
        finished_within(&handle, 200).await,
        "the worker is still waiting: was a wake-up lost?"
    );
    handle.await.unwrap()
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let done = runtime.block_on(scenario());
    println!("worker processed {done:?}");
    assert_eq!(done, [1, 2, 3, 4, 5, 6], "every submitted job runs once");
    println!("tokio-notify-wakeups: ok processed={}", done.len());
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
    fn a_burst_and_later_jobs_all_run() {
        assert_eq!(block_on(scenario()), [1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn close_drains_jobs_submitted_before_it() {
        let done = block_on(async {
            let jobs = Arc::new(Jobs::default());
            jobs.submit(7);
            jobs.submit(8);
            jobs.close();
            worker(jobs).await
        });
        assert_eq!(done, [7, 8]);
    }

    #[test]
    fn an_empty_closed_list_ends_at_once() {
        let jobs = Jobs::default();
        jobs.close();
        assert_eq!(block_on(jobs.next_job()), None);
    }
}
