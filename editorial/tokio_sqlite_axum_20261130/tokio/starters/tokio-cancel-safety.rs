//! Lab: a batch reader loses messages when its future is dropped.
//! Run it, read the loss report, then fix `fill_batch`.
//! Run: cargo run    Tests: cargo test
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::Poll;
use tokio::runtime::Builder;
use tokio::sync::{mpsc, watch};
use tokio::task::{JoinHandle, yield_now};

const BATCH: usize = 3;

enum Raced<T> {
    Done(T),
    Stopped,
}

/// Poll `work` until it finishes or `stop` changes. On stop, `work` is
/// dropped where it is suspended: whatever lives only inside it is gone.
async fn race<F: Future>(work: F, stop: &mut watch::Receiver<bool>) -> Raced<F::Output> {
    let mut work = pin!(work);
    let mut changed = pin!(stop.changed());
    poll_fn(|cx| {
        if changed.as_mut().poll(cx).is_ready() {
            return Poll::Ready(Raced::Stopped);
        }
        work.as_mut().poll(cx).map(Raced::Done)
    })
    .await
}

/// Fill `batch` up to `n` messages. Returns false when the channel closed.
///
/// TODO: this version collects into a local vector and copies it into
/// `batch` only at the end. If the future is dropped while waiting for
/// the third message, the first two vanish with it. Make every received
/// message land in the caller-owned `batch` immediately.
async fn fill_batch(rx: &mut mpsc::Receiver<u32>, batch: &mut Vec<u32>, n: usize) -> bool {
    let mut local = Vec::new();
    while batch.len() + local.len() < n {
        match rx.recv().await {
            Some(message) => local.push(message),
            None => {
                batch.extend(local);
                return false;
            }
        }
    }
    batch.extend(local);
    true
}

async fn worker(mut rx: mpsc::Receiver<u32>, mut stop: watch::Receiver<bool>) -> Vec<u32> {
    let mut processed = Vec::new();
    let mut batch = Vec::new();
    loop {
        match race(fill_batch(&mut rx, &mut batch, BATCH), &mut stop).await {
            Raced::Done(open) => {
                processed.append(&mut batch);
                if !open {
                    return processed;
                }
            }
            Raced::Stopped => {
                // Keep the partial batch, then drain what is still queued.
                processed.append(&mut batch);
                rx.close();
                while let Some(message) = rx.recv().await {
                    processed.push(message);
                }
                return processed;
            }
        }
    }
}

async fn settle<T>(handle: &JoinHandle<T>) {
    for _ in 0..100 {
        if handle.is_finished() {
            return;
        }
        yield_now().await;
    }
}

async fn scenario() -> (usize, Vec<u32>) {
    let (tx, rx) = mpsc::channel(8);
    let (stop, stop_rx) = watch::channel(false);
    let handle = tokio::spawn(worker(rx, stop_rx));
    for message in 1..=5 {
        tx.send(message).await.unwrap();
    }
    // Batch [1, 2, 3] completes; the next batch holds 4 and 5 and waits.
    settle(&handle).await;
    stop.send(true).unwrap();
    settle(&handle).await;
    assert!(handle.is_finished(), "worker did not stop");
    (5, handle.await.unwrap())
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let (accepted, processed) = runtime.block_on(scenario());
    println!("accepted {accepted}, processed {processed:?}");
    let lost: Vec<u32> = (1..=5).filter(|m| !processed.contains(m)).collect();
    if !lost.is_empty() {
        println!("lost {lost:?}: they lived only inside the dropped future");
    }
    assert!(lost.is_empty(), "accepted messages were lost");
    assert_eq!(processed, [1, 2, 3, 4, 5]);
    println!("tokio-cancel-safety: ok processed={}", processed.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runtime() -> tokio::runtime::Runtime {
        Builder::new_current_thread().build().unwrap()
    }

    #[test]
    fn stop_mid_batch_keeps_the_partial_batch() {
        assert_eq!(runtime().block_on(scenario()).1, [1, 2, 3, 4, 5]);
    }

    #[test]
    fn dropped_fill_keeps_what_it_already_received() {
        runtime().block_on(async {
            let (tx, mut rx) = mpsc::channel(4);
            tx.send(7).await.unwrap();
            let mut batch = Vec::new();
            {
                let mut fill = pin!(fill_batch(&mut rx, &mut batch, 3));
                // One poll receives 7 and then waits for more.
                poll_fn(|cx| {
                    assert!(fill.as_mut().poll(cx).is_pending());
                    Poll::Ready(())
                })
                .await;
            } // the future is dropped here
            assert_eq!(batch, [7]);
        });
    }

    #[test]
    fn closed_channel_ends_with_a_short_batch() {
        runtime().block_on(async {
            let (tx, mut rx) = mpsc::channel(4);
            tx.send(1).await.unwrap();
            drop(tx);
            let mut batch = Vec::new();
            assert!(!fill_batch(&mut rx, &mut batch, 3).await);
            assert_eq!(batch, [1]);
        });
    }
}
