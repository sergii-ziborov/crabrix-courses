//! Lab: the pipeline finishes once metrics stop keeping the queue open.
//! Run: cargo run    Tests: cargo test
use std::sync::{Arc, Mutex};
use tokio::runtime::Builder;
use tokio::sync::mpsc;
use tokio::task::{JoinHandle, yield_now};

type Trace = Arc<Mutex<Vec<String>>>;

fn event(trace: &Trace, line: String) {
    trace.lock().unwrap().push(line);
}

/// Metrics observe the queue through a weak sender: it does not count as
/// a producer, so the queue closes when the real producers are gone.
struct Metrics {
    queue: mpsc::WeakSender<u32>,
}

impl Metrics {
    fn free_slots(&self) -> usize {
        self.queue.upgrade().map_or(0, |tx| tx.capacity())
    }
}

async fn worker(mut rx: mpsc::Receiver<u32>, trace: Trace) -> u32 {
    let mut total = 0;
    loop {
        event(&trace, format!("worker: waiting in recv (total {total})"));
        let Some(job) = rx.recv().await else { break };
        event(&trace, format!("worker: got job {job}"));
        total += job;
    }
    event(&trace, "worker: queue closed, exiting".to_string());
    total
}

/// Gives the worker a bounded number of scheduler turns.
async fn finished_within<T>(handle: &JoinHandle<T>, turns: usize) -> bool {
    for _ in 0..turns {
        if handle.is_finished() {
            return true;
        }
        yield_now().await;
    }
    false
}

async fn pipeline(trace: Trace) -> Result<u32, String> {
    let (tx, rx) = mpsc::channel(4);
    let metrics = Metrics {
        queue: tx.downgrade(),
    };
    let handle = tokio::spawn(worker(rx, trace.clone()));
    for job in 1..=5 {
        tx.send(job).await.unwrap();
        event(
            &trace,
            format!("main: sent job {job}, free {}", metrics.free_slots()),
        );
    }
    drop(tx);
    event(
        &trace,
        "main: producer done, dropped its sender".to_string(),
    );
    if !finished_within(&handle, 200).await {
        let senders = metrics.queue.strong_count();
        return Err(format!(
            "stuck: worker still running, {senders} sender(s) alive"
        ));
    }
    Ok(handle.await.unwrap())
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let trace = Trace::default();
    let result = runtime.block_on(pipeline(trace.clone()));
    for line in trace.lock().unwrap().iter() {
        println!("{line}");
    }
    match result {
        Ok(total) => {
            assert_eq!(total, 15);
            println!("tokio-stuck-task-debugging: ok total={total}");
        }
        Err(report) => {
            println!("{report}");
            panic!("the pipeline is stuck; read the trace above");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipeline_finishes_and_sums_every_job() {
        let rt = Builder::new_current_thread().build().unwrap();
        assert_eq!(rt.block_on(pipeline(Trace::default())), Ok(15));
    }

    #[test]
    fn worker_exits_when_the_last_sender_drops() {
        let rt = Builder::new_current_thread().build().unwrap();
        let trace = Trace::default();
        let total = rt.block_on(async {
            let (tx, rx) = mpsc::channel(2);
            tx.send(4).await.unwrap();
            drop(tx);
            worker(rx, trace.clone()).await
        });
        assert_eq!(total, 4);
        assert!(trace.lock().unwrap().last().unwrap().contains("exiting"));
    }
}
