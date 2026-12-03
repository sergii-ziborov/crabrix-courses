//! Crabrix check for `tokio-cancel-safety` (cargo-harness-v1).
//! Runs after the learner's `main` and calls the lab's own items.
use super::*;
use ::std::future::{Future, poll_fn};
use ::std::task::Poll;
use ::tokio::runtime::Builder;
use ::tokio::sync::{mpsc, watch};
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

/// Polls `future` exactly once and drops it, as a lost `select!` branch would be.
async fn poll_once_then_drop<F: Future>(future: F) -> bool {
    let mut future = ::std::pin::pin!(future);
    poll_fn(|cx| Poll::Ready(future.as_mut().poll(cx).is_pending())).await
}

pub fn run() {
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        // A fill dropped while it waits for a third message keeps the first two.
        let (tx, mut rx) = mpsc::channel(8);
        tx.try_send(7).unwrap();
        tx.try_send(8).unwrap();
        let mut batch = Vec::new();
        let pending = poll_once_then_drop(fill_batch(&mut rx, &mut batch, 3)).await;
        ::std::assert!(
            pending,
            "crabrix check: fill_batch must wait for a third message"
        );
        ::std::assert_eq!(
            batch,
            [7, 8],
            "crabrix check: messages received before the future was dropped were lost: push each one into batch at once"
        );

        // The next fill continues the same batch and takes no more than n.
        tx.try_send(9).unwrap();
        tx.try_send(10).unwrap();
        let open = bounded(100, "fill_batch with messages queued", fill_batch(&mut rx, &mut batch, 3)).await;
        ::std::assert!(
            open && batch == [7, 8, 9],
            "crabrix check: fill_batch must stop at n messages and return true, got {batch:?}"
        );
        ::std::assert_eq!(
            rx.try_recv().ok(),
            Some(10),
            "crabrix check: fill_batch must not take more than n messages"
        );

        // A closed channel ends with a short batch.
        let (tx, mut rx) = mpsc::channel(4);
        tx.try_send(1).unwrap();
        drop(tx);
        let mut batch = Vec::new();
        let open = bounded(100, "fill_batch on a closed channel", fill_batch(&mut rx, &mut batch, 3)).await;
        ::std::assert!(
            !open && batch == [1],
            "crabrix check: a closed channel must end the fill with false and keep the short batch"
        );

        // The lab's worker, stopped while its second batch waits, loses nothing.
        let (tx, rx) = mpsc::channel(8);
        let (stop, stop_rx) = watch::channel(false);
        let worker = ::tokio::spawn(worker(rx, stop_rx));
        for message in 1..=5 {
            tx.try_send(message).unwrap();
        }
        for _ in 0..50 {
            yield_now().await;
        }
        stop.send(true).unwrap();
        let processed = match bounded(500, "the worker after stop", worker).await {
            Ok(processed) => processed,
            Err(error) => ::std::panic!("crabrix check: the worker did not complete: {error}"),
        };
        ::std::assert_eq!(
            processed,
            [1, 2, 3, 4, 5],
            "crabrix check: stopping in the middle of a batch lost accepted messages"
        );
        drop(tx);
    });
    println!("tokio-cancel-safety: verified");
}
