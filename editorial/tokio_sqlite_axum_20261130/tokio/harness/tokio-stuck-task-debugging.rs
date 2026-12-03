//! Crabrix check for `tokio-stuck-task-debugging` (cargo-harness-v1).
//! Runs after the learner's `main` and calls the lab's own items.
use super::*;
use ::std::future::{Future, poll_fn};
use ::std::task::Poll;
use ::tokio::runtime::Builder;
use ::tokio::sync::mpsc;
use ::tokio::task::yield_now;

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

pub fn run() {
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        // The worker sums every job and exits once the last sender is gone.
        let trace = Trace::default();
        let (tx, rx) = mpsc::channel(2);
        let worker = ::tokio::spawn(worker(rx, trace.clone()));
        for job in [4, 6] {
            let sent = bounded(100, "sending a job", tx.send(job)).await;
            ::std::assert!(sent.is_ok(), "crabrix check: the worker stopped receiving");
        }
        drop(tx);
        match bounded(200, "the worker after its last sender dropped", worker).await {
            Ok(total) => ::std::assert_eq!(
                total, 10,
                "crabrix check: the worker must sum every job"
            ),
            Err(error) => ::std::panic!("crabrix check: the worker did not complete: {error}"),
        }

        // The pipeline must finish: nothing may keep the queue open.
        let trace = Trace::default();
        let result = bounded(2_000, "pipeline", pipeline(trace.clone())).await;
        let lines = trace.lock().unwrap().clone();
        match result {
            Ok(total) => ::std::assert_eq!(
                total, 15,
                "crabrix check: the pipeline must sum jobs 1 to 5"
            ),
            Err(report) => ::std::panic!(
                "crabrix check: the pipeline is still stuck ({report}): something else keeps a Sender alive"
            ),
        }
        let jobs: Vec<&str> = lines
            .iter()
            .map(String::as_str)
            .filter(|line| line.starts_with("worker: got job"))
            .collect();
        ::std::assert_eq!(
            jobs,
            [
                "worker: got job 1",
                "worker: got job 2",
                "worker: got job 3",
                "worker: got job 4",
                "worker: got job 5"
            ],
            "crabrix check: the worker must receive jobs 1 to 5 once, in order"
        );
        ::std::assert_eq!(
            lines
                .iter()
                .rev()
                .find(|line| line.starts_with("worker:"))
                .map(String::as_str),
            Some("worker: queue closed, exiting"),
            "crabrix check: the worker must see the queue close and exit"
        );
    });
    println!("tokio-stuck-task-debugging: verified");
}
