//! Crabrix check for `tokio-channel-batching` (cargo-harness-v1).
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

/// `events` already queued, the channel closed: the learner's `write_batches` alone.
async fn backlog(events: u32, limit: usize) -> Vec<Vec<u32>> {
    let (tx, rx) = mpsc::channel(64);
    for event in 0..events {
        tx.try_send(event).unwrap();
    }
    drop(tx);
    let mut store = Store::default();
    bounded(
        1_000,
        "write_batches on a closed backlog",
        write_batches(rx, &mut store, limit),
    )
    .await;
    store.writes
}

/// A live producer that pauses for six turns after every seventh event.
async fn stream(events: u32, limit: usize) -> Vec<Vec<u32>> {
    let (tx, rx) = mpsc::channel(8);
    let producer = ::tokio::spawn(async move {
        for event in 0..events {
            if tx.send(event).await.is_err() {
                return;
            }
            if event % 7 == 6 {
                for _ in 0..6 {
                    yield_now().await;
                }
            }
        }
    });
    let mut store = Store::default();
    bounded(
        5_000,
        "write_batches on a live stream (does it stop when recv_many returns 0?)",
        write_batches(rx, &mut store, limit),
    )
    .await;
    if let Err(error) = bounded(1_000, "the producer", producer).await {
        ::std::panic!("crabrix check: the producer did not complete: {error}");
    }
    store.writes
}

pub fn run() {
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        let mut store = Store::default();
        bounded(10, "Store::write", store.write(&[1, 2])).await;
        ::std::assert_eq!(
            store.writes,
            [::std::vec![1, 2]],
            "crabrix check: Store::write must record the batch it was given"
        );

        ::std::assert_eq!(
            backlog(10, 4).await,
            [
                ::std::vec![0, 1, 2, 3],
                ::std::vec![4, 5, 6, 7],
                ::std::vec![8, 9]
            ],
            "crabrix check: a backlog of 10 with limit 4 must be written as 4, 4 and a short tail of 2"
        );
        ::std::assert_eq!(
            backlog(5, 1).await,
            [
                ::std::vec![0],
                ::std::vec![1],
                ::std::vec![2],
                ::std::vec![3],
                ::std::vec![4]
            ],
            "crabrix check: limit 1 must write every event on its own"
        );
        ::std::assert!(
            backlog(0, 4).await.is_empty(),
            "crabrix check: a closed, empty channel must write nothing"
        );

        for limit in [5, 3] {
            let writes = stream(23, limit).await;
            ::std::assert_eq!(
                writes.concat(),
                (0..23).collect::<Vec<u32>>(),
                "crabrix check: every event must be stored once, in order"
            );
            ::std::assert!(
                writes.iter().all(|batch| (1..=limit).contains(&batch.len())),
                "crabrix check: every write must hold between 1 and {limit} events"
            );
            if limit == 5 {
                ::std::assert!(
                    writes.len() < 23 / 2,
                    "crabrix check: {} writes for 23 events: batching should save most round trips",
                    writes.len()
                );
            }
        }
    });
    println!("tokio-channel-batching: verified");
}
