//! Crabrix check for `tokio-broadcast-fanout` (cargo-harness-v1).
//! Runs after the learner's `main` and calls the lab's own items.
use super::*;
use ::std::future::{Future, poll_fn};
use ::std::task::Poll;
use ::tokio::runtime::Builder;
use ::tokio::sync::broadcast;
use ::tokio::task::{JoinError, yield_now};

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

fn joined<T>(result: Result<T, JoinError>, what: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => ::std::panic!("crabrix check: {what} did not complete: {error}"),
    }
}

pub fn run() {
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        // Three messages behind a buffer of two: skip, count, continue.
        let (tx, rx) = broadcast::channel(2);
        for tick in 0..5 {
            tx.send(tick).unwrap();
        }
        drop(tx);
        let seen = bounded(100, "consume on a closed channel", consume(rx, 0)).await;
        ::std::assert!(
            seen.got == [3, 4] && seen.skipped == 3,
            "crabrix check: a receiver 3 messages behind a buffer of 2 must count 3 skipped and still get [3, 4]; got {:?} with {} skipped",
            seen.got,
            seen.skipped
        );

        // Every subscriber gets its own copy.
        let (tx, a) = broadcast::channel(8);
        let b = tx.subscribe();
        for tick in 0..3 {
            tx.send(tick).unwrap();
        }
        drop(tx);
        let a = bounded(100, "consume", consume(a, 0)).await;
        let b = bounded(100, "consume", consume(b, 2)).await;
        ::std::assert!(
            a.got == [0, 1, 2] && b.got == [0, 1, 2] && a.skipped == 0 && b.skipped == 0,
            "crabrix check: every subscriber must receive every message"
        );

        // Live: a fast and a slow subscriber; the slow one lags and keeps going.
        let (tx, fast_rx) = broadcast::channel(4);
        let slow_rx = tx.subscribe();
        let fast = ::tokio::spawn(consume(fast_rx, 0));
        let slow = ::tokio::spawn(consume(slow_rx, 3));
        for tick in 0..24 {
            let _ = tx.send(tick);
            if tick % 2 == 1 {
                yield_now().await;
            }
        }
        drop(tx);
        let fast = joined(bounded(1_000, "the fast subscriber", fast).await, "the fast subscriber");
        let slow = joined(bounded(1_000, "the slow subscriber", slow).await, "the slow subscriber");
        ::std::assert!(
            fast.got == (0..24).collect::<Vec<u32>>() && fast.skipped == 0,
            "crabrix check: a fast subscriber must receive every message"
        );
        ::std::assert!(
            slow.skipped > 0,
            "crabrix check: the slow subscriber lagged but counted nothing as skipped"
        );
        ::std::assert_eq!(
            slow.got.len() as u64 + slow.skipped,
            24,
            "crabrix check: every message must be either received or counted as skipped"
        );
        ::std::assert!(
            slow.got.last() == Some(&23) && slow.got.windows(2).all(|pair| pair[0] < pair[1]),
            "crabrix check: a lagging subscriber must keep receiving, in order, until the channel closes"
        );
    });
    println!("tokio-broadcast-fanout: verified");
}
