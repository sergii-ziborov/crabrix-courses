//! Crabrix check for `tokio-bounded-channel` (cargo-harness-v1).
//! Runs after the learner's `main` and calls the lab's own items.
use super::*;
use ::std::future::{Future, poll_fn};
use ::std::task::Poll;
use ::tokio::runtime::Builder;
use ::tokio::sync::mpsc::{self, error::TrySendError};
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
    let (tx, mut rx) = mpsc::channel::<u32>(4);
    ::std::assert_eq!(
        queued(&tx),
        0,
        "crabrix check: an empty queue has 0 queued messages"
    );
    for n in 1..=3 {
        tx.try_send(n).unwrap();
    }
    ::std::assert_eq!(
        queued(&tx),
        3,
        "crabrix check: queued must count every message sent but not yet received"
    );
    ::std::assert_eq!(
        rx.try_recv().ok(),
        Some(1),
        "crabrix check: queued must not take messages out of the queue"
    );
    ::std::assert_eq!(
        queued(&tx),
        2,
        "crabrix check: receiving a message frees one slot"
    );
    tx.try_send(4).unwrap();
    tx.try_send(5).unwrap();
    ::std::assert_eq!(
        queued(&tx),
        4,
        "crabrix check: a full queue of 4 has 4 queued messages"
    );

    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        // The sender stays alive: only closing the receiver lets the drain end.
        let (tx, mut rx) = mpsc::channel::<u32>(5);
        for n in [10, 11, 12] {
            tx.try_send(n).unwrap();
        }
        let drained = bounded(
            200,
            "close_and_drain with a live sender (is the receiver closed before draining?)",
            close_and_drain(&mut rx),
        )
        .await;
        ::std::assert_eq!(
            drained,
            [10, 11, 12],
            "crabrix check: close_and_drain must return every queued message, in order"
        );
        ::std::assert!(
            ::std::matches!(tx.try_send(13), Err(TrySendError::Closed(13))),
            "crabrix check: after close_and_drain the queue must refuse new sends"
        );

        let (idle, mut empty) = mpsc::channel::<u32>(2);
        let drained = bounded(
            200,
            "close_and_drain of an empty queue",
            close_and_drain(&mut empty),
        )
        .await;
        ::std::assert!(
            drained.is_empty() && idle.is_closed(),
            "crabrix check: an empty queue must be closed and drain to nothing"
        );
    });
    println!("tokio-bounded-channel: verified");
}
