//! Lab: a bounded queue holds at most `capacity` messages, and closing
//! it stops new sends without losing the ones already queued.
//! Run: cargo run    Tests: cargo test
use tokio::runtime::Builder;
use tokio::sync::mpsc::{self, error::TrySendError};
use tokio::task::yield_now;

/// TODO 1: how many messages are queued right now?
/// Use only the sender: `max_capacity()` and `capacity()`.
fn queued<T>(tx: &mpsc::Sender<T>) -> usize {
    todo!("queued messages for a channel of {}", tx.max_capacity())
}

/// TODO 2: stop admission, then drain. Close the receiver so every
/// later send fails, and receive until `recv` returns `None`.
async fn close_and_drain(rx: &mut mpsc::Receiver<u32>) -> Vec<u32> {
    todo!("close the channel and drain {} queued messages", rx.len())
}

/// Runs `close_and_drain` as a task with 100 scheduler turns, so a drain
/// that never ends fails with a message instead of hanging.
async fn drain_or_report(mut rx: mpsc::Receiver<u32>) -> (Vec<u32>, mpsc::Receiver<u32>) {
    let task = tokio::spawn(async move {
        let drained = close_and_drain(&mut rx).await;
        (drained, rx)
    });
    for _ in 0..100 {
        if task.is_finished() {
            return task.await.unwrap();
        }
        yield_now().await;
    }
    panic!("the drain never ended: is the receiver closed before draining?");
}

async fn scenario() -> Vec<u32> {
    let (tx, mut rx) = mpsc::channel::<u32>(3);
    for n in 1..=3 {
        tx.try_send(n).expect("room for three");
        println!("sent {n}, queued {}", queued(&tx));
    }
    assert_eq!(queued(&tx), 3);
    match tx.try_send(4) {
        Err(TrySendError::Full(rejected)) => println!("full: {rejected} was handed back"),
        other => panic!("a full queue must refuse, got {other:?}"),
    }
    assert_eq!(rx.recv().await, Some(1));
    assert_eq!(queued(&tx), 2, "receiving frees one slot");
    tx.try_send(4).expect("one slot is free again");

    let (drained, _rx) = drain_or_report(rx).await;
    let refused = tx.send(5).await.expect_err("a closed channel refuses");
    println!("after close: drained {drained:?}, refused {}", refused.0);
    drained
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let drained = runtime.block_on(scenario());
    assert_eq!(drained, [2, 3, 4], "close keeps every queued message");
    println!("tokio-bounded-channel: ok");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runtime() -> tokio::runtime::Runtime {
        Builder::new_current_thread().build().unwrap()
    }

    #[test]
    fn queued_counts_sent_but_not_received() {
        let (tx, _rx) = mpsc::channel::<u8>(4);
        assert_eq!(queued(&tx), 0);
        tx.try_send(1).unwrap();
        tx.try_send(2).unwrap();
        assert_eq!(queued(&tx), 2);
    }

    #[test]
    fn close_keeps_queued_messages_and_refuses_new_ones() {
        runtime().block_on(async {
            let (tx, rx) = mpsc::channel(4);
            tx.send(10).await.unwrap();
            tx.send(11).await.unwrap();
            let (drained, _rx) = drain_or_report(rx).await;
            assert_eq!(drained, [10, 11]);
            assert!(matches!(tx.try_send(12), Err(TrySendError::Closed(12))));
        });
    }

    #[test]
    fn whole_scenario_drains_in_order() {
        assert_eq!(runtime().block_on(scenario()), [2, 3, 4]);
    }
}
