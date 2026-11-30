//! Lab: the consumer may run at most `limit` jobs at once.
//! Run: cargo run    Tests: cargo test
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::runtime::Builder;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::task::{JoinSet, yield_now};

/// Counts tasks that exist (spawned, not finished) and their peak.
#[derive(Default)]
struct Gauge {
    alive: AtomicUsize,
    peak: AtomicUsize,
}

impl Gauge {
    fn enter(&self) {
        let now = self.alive.fetch_add(1, Ordering::SeqCst) + 1;
        self.peak.fetch_max(now, Ordering::SeqCst);
    }
    fn exit(&self) {
        self.alive.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Spawning needs a permit you already hold: the type makes you
/// acquire capacity *before* a task exists.
fn spawn_job(set: &mut JoinSet<u32>, permit: OwnedSemaphorePermit, n: u32, gauge: Arc<Gauge>) {
    gauge.enter();
    set.spawn(async move {
        let _permit = permit; // released when the job ends
        yield_now().await;
        yield_now().await;
        gauge.exit();
        n * n
    });
}

/// Acquire a permit, then spawn; a closed semaphore stops admission.
async fn process_all(items: Vec<u32>, limit: Arc<Semaphore>, gauge: Arc<Gauge>) -> Vec<u32> {
    let mut set = JoinSet::new();
    for n in items {
        let Ok(permit) = limit.clone().acquire_owned().await else {
            break;
        };
        spawn_job(&mut set, permit, n, gauge.clone());
    }
    let mut results = Vec::new();
    while let Some(result) = set.join_next().await {
        results.push(result.unwrap());
    }
    results.sort_unstable();
    results
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let limit = Arc::new(Semaphore::new(2));
    let gauge = Arc::new(Gauge::default());
    let results = runtime.block_on(process_all((1..=6).collect(), limit.clone(), gauge.clone()));
    let peak = gauge.peak.load(Ordering::SeqCst);
    println!("results {results:?}, peak alive {peak}");
    assert_eq!(results, [1, 4, 9, 16, 25, 36]);
    assert_eq!(peak, 2, "two jobs overlap, never three");
    assert_eq!(limit.available_permits(), 2, "every permit came back");
    println!("tokio-semaphore-concurrency: ok peak={peak}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(items: Vec<u32>, permits: usize, close_first: bool) -> (Vec<u32>, usize) {
        let limit = Arc::new(Semaphore::new(permits));
        if close_first {
            limit.close();
        }
        let gauge = Arc::new(Gauge::default());
        let rt = Builder::new_current_thread().build().unwrap();
        let results = rt.block_on(process_all(items, limit, gauge.clone()));
        (results, gauge.peak.load(Ordering::SeqCst))
    }

    #[test]
    fn one_permit_runs_jobs_one_at_a_time() {
        assert_eq!(run(vec![3, 1, 2], 1, false), (vec![1, 4, 9], 1));
    }

    #[test]
    fn closed_semaphore_stops_admission() {
        assert_eq!(run(vec![1, 2, 3], 2, true), (vec![], 0));
    }

    #[test]
    fn many_permits_do_not_exceed_the_work() {
        assert_eq!(run(vec![2, 2], 8, false).1, 2);
    }
}
