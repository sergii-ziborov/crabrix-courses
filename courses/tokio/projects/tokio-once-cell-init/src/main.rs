//! Lab: five requests need a client that is expensive to create. Create
//! it once, share it, and retry creation if the first attempt fails.
//! Run: cargo run    Tests: cargo test
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use tokio::runtime::Builder;
use tokio::sync::OnceCell;
use tokio::task::{JoinSet, yield_now};

#[derive(Debug, Clone, PartialEq)]
struct Client {
    generation: u32,
}

#[derive(Debug, Clone, PartialEq)]
enum ConnectError {
    Refused,
}

/// Connecting takes three turns. The first `failures` attempts are refused.
struct Connector {
    attempts: AtomicU32,
    failures: u32,
}

impl Connector {
    async fn connect(&self) -> Result<Client, ConnectError> {
        let attempt = self.attempts.fetch_add(1, Ordering::SeqCst) + 1;
        for _ in 0..3 {
            yield_now().await;
        }
        if attempt <= self.failures {
            Err(ConnectError::Refused)
        } else {
            Ok(Client {
                generation: attempt,
            })
        }
    }
}

/// TODO: return the shared client, creating it with
/// `connector.connect()` only if it does not exist yet. Concurrent callers
/// must not connect in parallel, a failed attempt must reach its caller
/// as `Err` and must not be stored, and the next caller tries again.
/// Hint: `OnceCell` has an async initializer that may fail.
async fn client(cell: &OnceCell<Client>, connector: &Connector) -> Result<Client, ConnectError> {
    todo!(
        "client exists: {}, attempts so far: {}",
        cell.initialized(),
        connector.attempts.load(Ordering::SeqCst)
    )
}

async fn scenario(requests: usize, failures: u32) -> (Vec<Result<Client, ConnectError>>, u32) {
    let cell = Arc::new(OnceCell::new());
    let connector = Arc::new(Connector {
        attempts: AtomicU32::new(0),
        failures,
    });
    let mut set = JoinSet::new();
    for request in 0..requests {
        let (cell, connector) = (cell.clone(), connector.clone());
        set.spawn(async move { (request, client(&cell, &connector).await) });
    }
    let mut results = vec![Err(ConnectError::Refused); requests];
    while let Some(done) = set.join_next().await {
        let (request, result) = done.unwrap();
        results[request] = result;
    }
    (results, connector.attempts.load(Ordering::SeqCst))
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let (results, attempts) = runtime.block_on(scenario(5, 1));
    println!("results {results:?}");
    println!("connect attempts: {attempts}");
    assert_eq!(
        results[0],
        Err(ConnectError::Refused),
        "the first attempt fails"
    );
    for result in &results[1..] {
        assert_eq!(result, &Ok(Client { generation: 2 }), "one shared client");
    }
    assert_eq!(attempts, 2, "one failed attempt, then exactly one more");
    println!("tokio-once-cell-init: ok attempts={attempts}");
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
    fn concurrent_callers_share_one_connection() {
        let (results, attempts) = block_on(scenario(4, 0));
        assert_eq!(attempts, 1);
        assert!(results.iter().all(|r| r == &Ok(Client { generation: 1 })));
    }

    #[test]
    fn a_failed_attempt_is_not_cached() {
        let (results, attempts) = block_on(scenario(2, 1));
        assert_eq!(
            results,
            [Err(ConnectError::Refused), Ok(Client { generation: 2 })]
        );
        assert_eq!(attempts, 2);
    }

    #[test]
    fn a_later_caller_reuses_the_stored_client() {
        let attempts = block_on(async {
            let cell = OnceCell::new();
            let connector = Connector {
                attempts: AtomicU32::new(0),
                failures: 0,
            };
            client(&cell, &connector).await.unwrap();
            client(&cell, &connector).await.unwrap();
            connector.attempts.load(Ordering::SeqCst)
        });
        assert_eq!(attempts, 1);
    }
}
