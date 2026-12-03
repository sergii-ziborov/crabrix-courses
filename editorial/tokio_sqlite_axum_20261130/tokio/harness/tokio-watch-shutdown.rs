//! Crabrix check for `tokio-watch-shutdown` (cargo-harness-v1).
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

pub fn run() {
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        // The producer stays alive, so only closing the receiver ends the drain.
        let (tx, mut rx) = mpsc::channel(4);
        tx.try_send(1).unwrap();
        tx.try_send(2).unwrap();
        let mut done = ::std::vec![0];
        bounded(
            200,
            "on_stop with a live producer (is the receiver closed before draining?)",
            on_stop(&mut rx, &mut done),
        )
        .await;
        ::std::assert_eq!(
            done,
            [0, 1, 2],
            "crabrix check: on_stop must append every queued message to done, in order"
        );
        ::std::assert!(
            tx.try_send(3).is_err(),
            "crabrix check: after on_stop the queue must refuse new messages"
        );

        let (_idle, mut rx) = mpsc::channel::<u32>(4);
        let mut done = Vec::new();
        bounded(
            200,
            "on_stop on an empty queue",
            on_stop(&mut rx, &mut done),
        )
        .await;
        ::std::assert!(
            done.is_empty(),
            "crabrix check: on_stop on an empty queue must add nothing"
        );

        // The worker: three messages handled, three more queued when stop arrives.
        let (tx, rx) = mpsc::channel(8);
        let (stop, stop_rx) = watch::channel(false);
        let worker = ::tokio::spawn(worker(rx, stop_rx));
        let mut accepted = Vec::new();
        for message in 1..=3 {
            tx.try_send(message).unwrap();
            accepted.push(message);
        }
        for _ in 0..10 {
            yield_now().await;
        }
        for message in 4..=6 {
            tx.try_send(message).unwrap();
            accepted.push(message);
        }
        stop.send(true).unwrap();
        yield_now().await;
        if tx.try_send(99).is_ok() {
            accepted.push(99);
        }
        // `tx` stays alive, like a producer that never exits on its own.
        let done = match bounded(1_000, "the worker after stop", worker).await {
            Ok(done) => done,
            Err(error) => ::std::panic!("crabrix check: the worker did not complete: {error}"),
        };
        ::std::assert_eq!(
            done,
            accepted,
            "crabrix check: every message the queue accepted must be processed after stop"
        );
        drop(tx);
    });
    println!("tokio-watch-shutdown: verified");
}
