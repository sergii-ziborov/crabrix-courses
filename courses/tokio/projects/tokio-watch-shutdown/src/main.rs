//! Lab: a watch channel tells the worker to stop. Stopping must not lose
//! any message the queue already accepted.
//! Run: cargo run    Tests: cargo test
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::Poll;
use tokio::runtime::Builder;
use tokio::sync::{mpsc, watch};
use tokio::task::{JoinHandle, yield_now};

enum Event {
    Message(u32),
    Stop,
    Closed,
}

/// Wait for whichever comes first: a stop signal or a message. This is
/// a two-branch, stop-first `select!` written with `poll_fn`, because
/// the device profile has no Tokio macros. Both branches are
/// cancel-safe, so the losing one can be dropped without losing data.
async fn next_event(rx: &mut mpsc::Receiver<u32>, stop: &mut watch::Receiver<bool>) -> Event {
    if *stop.borrow_and_update() {
        return Event::Stop;
    }
    let mut changed = pin!(stop.changed());
    poll_fn(|cx| {
        // Ok: the value changed. Err: the sender is gone. Both mean stop.
        if changed.as_mut().poll(cx).is_ready() {
            return Poll::Ready(Event::Stop);
        }
        match rx.poll_recv(cx) {
            Poll::Ready(Some(message)) => Poll::Ready(Event::Message(message)),
            Poll::Ready(None) => Poll::Ready(Event::Closed),
            Poll::Pending => Poll::Pending,
        }
    })
    .await
}

/// TODO: shut down without losing accepted work. Close the receiver so
/// producers are refused from now on, then receive until `None` and
/// push every drained message into `done`.
async fn on_stop(rx: &mut mpsc::Receiver<u32>, done: &mut Vec<u32>) {
    todo!(
        "stop admission and drain {} messages after {done:?}",
        rx.len()
    )
}

async fn worker(mut rx: mpsc::Receiver<u32>, mut stop: watch::Receiver<bool>) -> Vec<u32> {
    let mut done = Vec::new();
    loop {
        match next_event(&mut rx, &mut stop).await {
            Event::Message(message) => done.push(message),
            Event::Stop => {
                on_stop(&mut rx, &mut done).await;
                return done;
            }
            Event::Closed => return done,
        }
    }
}

/// Give the worker a bounded number of scheduler turns instead of hanging.
async fn finished_within<T>(handle: &JoinHandle<T>, turns: usize) -> bool {
    for _ in 0..turns {
        if handle.is_finished() {
            return true;
        }
        yield_now().await;
    }
    handle.is_finished()
}

async fn scenario() -> (usize, Vec<u32>) {
    let (tx, rx) = mpsc::channel(8);
    let (stop, stop_rx) = watch::channel(false);
    let handle = tokio::spawn(worker(rx, stop_rx));
    let mut accepted = 0;
    for message in 1..=6 {
        tx.send(message).await.unwrap();
        accepted += 1;
    }
    stop.send(true).unwrap();
    yield_now().await;
    // A late producer: accepted only if the queue is still open.
    if tx.send(99).await.is_ok() {
        accepted += 1;
    }
    // `tx` stays alive, like a producer that never exits on its own.
    assert!(
        finished_within(&handle, 1_000).await,
        "worker still waits in recv: did it close the receiver?"
    );
    (accepted, handle.await.unwrap())
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let (accepted, done) = runtime.block_on(scenario());
    println!("accepted {accepted}, processed {done:?}");
    assert_eq!(done.len(), accepted, "an accepted message was lost");
    assert_eq!(done, [1, 2, 3, 4, 5, 6]);
    println!("tokio-watch-shutdown: ok processed={}", done.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runtime() -> tokio::runtime::Runtime {
        Builder::new_current_thread().build().unwrap()
    }

    #[test]
    fn stop_drains_every_accepted_message() {
        let (accepted, done) = runtime().block_on(scenario());
        assert_eq!((accepted, done), (6, vec![1, 2, 3, 4, 5, 6]));
    }

    #[test]
    fn on_stop_refuses_later_sends() {
        runtime().block_on(async {
            let (tx, mut rx) = mpsc::channel(4);
            tx.send(1).await.unwrap();
            let mut done = vec![0];
            on_stop(&mut rx, &mut done).await;
            assert_eq!(done, [0, 1]);
            assert!(tx.send(2).await.is_err());
        });
    }

    #[test]
    fn dropped_sender_ends_the_worker_normally() {
        runtime().block_on(async {
            let (tx, rx) = mpsc::channel(4);
            let (_stop, stop_rx) = watch::channel(false);
            tx.send(5).await.unwrap();
            drop(tx);
            assert_eq!(worker(rx, stop_rx).await, [5]);
        });
    }
}
