//! Lab: a writer stores events in batches. One store write costs the same
//! two turns for one event or for many, so batching saves round trips.
//! Run: cargo run    Tests: cargo test
use tokio::runtime::Builder;
use tokio::sync::mpsc;
use tokio::task::{JoinHandle, yield_now};

const LIMIT: usize = 5;
const EVENTS: u32 = 23;

/// A store that records every write (one round trip each).
#[derive(Debug, Default)]
struct Store {
    writes: Vec<Vec<u32>>,
}

impl Store {
    async fn write(&mut self, batch: &[u32]) {
        yield_now().await;
        yield_now().await;
        self.writes.push(batch.to_vec());
    }
}

/// TODO: write the events in batches of at most `limit`.
/// `rx.recv_many(&mut buffer, limit).await` waits for at least one event,
/// then appends every event already queued, up to `limit`, and returns how
/// many it appended; it returns 0 only when the channel is closed and
/// empty. Write each batch with `store.write(&buffer).await`. Note that
/// `recv_many` appends: the buffer keeps what you leave in it.
async fn write_batches(mut rx: mpsc::Receiver<u32>, store: &mut Store, limit: usize) {
    todo!(
        "batch {} queued events into {} writes so far, {limit} per write",
        rx.len(),
        store.writes.len()
    )
}

/// Sends `events` events; pauses for six turns after every seventh.
async fn produce(tx: mpsc::Sender<u32>, events: u32) {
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
}

async fn finished_within<T>(handle: &JoinHandle<T>, turns: usize) -> bool {
    for _ in 0..turns {
        if handle.is_finished() {
            return true;
        }
        yield_now().await;
    }
    handle.is_finished()
}

async fn scenario(events: u32, limit: usize) -> Store {
    let (tx, rx) = mpsc::channel(8);
    let producer = tokio::spawn(produce(tx, events));
    let writer = tokio::spawn(async move {
        let mut store = Store::default();
        write_batches(rx, &mut store, limit).await;
        store
    });
    assert!(
        finished_within(&writer, 1_000).await,
        "the writer never finished: does it stop when recv_many returns 0?"
    );
    producer.await.unwrap();
    writer.await.unwrap()
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let store = runtime.block_on(scenario(EVENTS, LIMIT));
    let sizes: Vec<usize> = store.writes.iter().map(Vec::len).collect();
    println!("{EVENTS} events in {} writes, sizes {sizes:?}", sizes.len());
    let stored: Vec<u32> = store.writes.concat();
    assert_eq!(
        stored,
        (0..EVENTS).collect::<Vec<_>>(),
        "every event once, in order"
    );
    assert!(
        sizes.iter().all(|&n| (1..=LIMIT).contains(&n)),
        "a batch broke the limit"
    );
    assert!(
        sizes.len() < EVENTS as usize / 2,
        "batching should save most round trips"
    );
    println!("tokio-channel-batching: ok writes={}", sizes.len());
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
    fn every_event_is_stored_once_in_order() {
        let store = block_on(scenario(EVENTS, LIMIT));
        assert_eq!(store.writes.concat(), (0..EVENTS).collect::<Vec<_>>());
    }

    #[test]
    fn a_backlog_is_cut_into_full_batches_and_a_short_tail() {
        let store = block_on(async {
            let (tx, rx) = mpsc::channel(32);
            for event in 0..10 {
                tx.send(event).await.unwrap();
            }
            drop(tx);
            let mut store = Store::default();
            write_batches(rx, &mut store, 4).await;
            store
        });
        assert_eq!(
            store.writes,
            [vec![0, 1, 2, 3], vec![4, 5, 6, 7], vec![8, 9]]
        );
    }

    #[test]
    fn a_closed_empty_channel_writes_nothing() {
        let store = block_on(async {
            let (tx, rx) = mpsc::channel::<u32>(1);
            drop(tx);
            let mut store = Store::default();
            write_batches(rx, &mut store, 4).await;
            store
        });
        assert!(store.writes.is_empty());
    }
}
