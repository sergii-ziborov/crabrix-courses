//! Lab: one publisher, three subscribers. A slow subscriber falls behind
//! the buffer and must account for what it skipped, then keep going.
//! Run: cargo run    Tests: cargo test
use tokio::runtime::Builder;
use tokio::sync::broadcast::{self, error::RecvError};
use tokio::task::yield_now;

const TICKS: u32 = 12;

#[derive(Debug, Default, PartialEq)]
struct Seen {
    got: Vec<u32>,
    skipped: u64,
}

/// Receive until the channel closes. `work` is how many turns each message
/// costs. On `Lagged(n)` the receiver has already jumped to the oldest
/// message still buffered: count the `n` skipped messages and continue.
async fn consume(mut rx: broadcast::Receiver<u32>, work: u32) -> Seen {
    let mut seen = Seen::default();
    loop {
        match rx.recv().await {
            Ok(tick) => {
                seen.got.push(tick);
                for _ in 0..work {
                    yield_now().await;
                }
            }
            Err(RecvError::Lagged(skipped)) => seen.skipped += skipped,
            Err(RecvError::Closed) => return seen,
        }
    }
}

/// Publishes `ticks` values, yielding after every second one. `send`
/// never waits: a full buffer overwrites its oldest value.
async fn publish(tx: broadcast::Sender<u32>, ticks: u32) {
    for tick in 0..ticks {
        tx.send(tick).expect("at least one subscriber");
        if tick % 2 == 1 {
            yield_now().await;
        }
    }
}

async fn scenario() -> (Seen, Seen, Seen) {
    let (tx, fast_rx) = broadcast::channel(4);
    let slow_rx = tx.subscribe();
    let fast = tokio::spawn(consume(fast_rx, 0));
    let slow = tokio::spawn(consume(slow_rx, 3));
    let publisher = tx.clone();
    let late = tokio::spawn(async move {
        for _ in 0..3 {
            yield_now().await;
        }
        // Subscribes mid-stream: sees only what is sent from now on.
        let rx = publisher.subscribe();
        drop(publisher);
        consume(rx, 0).await
    });
    publish(tx, TICKS).await;
    (
        fast.await.unwrap(),
        slow.await.unwrap(),
        late.await.unwrap(),
    )
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let (fast, slow, late) = runtime.block_on(scenario());
    println!("fast {fast:?}");
    println!("slow {slow:?}");
    println!("late {late:?}");
    assert_eq!(
        fast.got,
        (0..TICKS).collect::<Vec<_>>(),
        "a fast subscriber gets everything"
    );
    assert_eq!(fast.skipped, 0);
    assert!(slow.skipped > 0, "the slow subscriber should lag");
    assert_eq!(
        slow.got.len() as u64 + slow.skipped,
        TICKS as u64,
        "every tick is either received or counted as skipped"
    );
    assert_eq!(
        slow.got.last(),
        Some(&(TICKS - 1)),
        "a lagging subscriber keeps going"
    );
    assert!(
        late.got.first().is_some_and(|&t| t > 0),
        "a late subscriber starts mid-stream"
    );
    assert_eq!(late.got.last(), Some(&(TICKS - 1)));
    println!("tokio-broadcast-fanout: ok skipped={}", slow.skipped);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(future)
    }

    #[test]
    fn a_receiver_behind_the_buffer_skips_then_continues() {
        let seen = block_on(async {
            let (tx, rx) = broadcast::channel(2);
            for tick in 0..5 {
                tx.send(tick).unwrap();
            }
            drop(tx);
            consume(rx, 0).await
        });
        assert_eq!(
            seen,
            Seen {
                got: vec![3, 4],
                skipped: 3
            }
        );
    }

    #[test]
    fn every_subscriber_gets_its_own_copy() {
        let (a, b) = block_on(async {
            let (tx, a) = broadcast::channel(8);
            let b = tx.subscribe();
            for tick in 0..3 {
                tx.send(tick).unwrap();
            }
            drop(tx);
            (consume(a, 0).await, consume(b, 0).await)
        });
        assert_eq!(a.got, [0, 1, 2]);
        assert_eq!(a, b);
    }
}
