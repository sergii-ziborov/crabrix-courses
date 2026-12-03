//! Crabrix check for `tokio-once-cell-init` (cargo-harness-v1).
//! Runs after the learner's `main` and calls the lab's own items.
use super::*;
use ::std::future::{Future, poll_fn};
use ::std::sync::Arc;
use ::std::sync::atomic::{AtomicU32, Ordering};
use ::std::task::Poll;
use ::tokio::runtime::Builder;
use ::tokio::sync::OnceCell;
use ::tokio::task::{JoinSet, yield_now};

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

fn connector(failures: u32) -> Connector {
    Connector {
        attempts: AtomicU32::new(0),
        failures,
    }
}

/// The generation of the client a caller got, or None for `Refused`.
fn generation(result: Result<Client, ConnectError>) -> Option<u32> {
    match result {
        Ok(client) => Some(client.generation),
        Err(ConnectError::Refused) => None,
    }
}

/// `requests` concurrent callers of the learner's `client`. Returns what each
/// caller got, in caller order, and the number of connect attempts.
async fn callers(requests: usize, failures: u32) -> (Vec<Option<u32>>, u32) {
    let cell = Arc::new(OnceCell::new());
    let connector = Arc::new(connector(failures));
    let mut set = JoinSet::new();
    for request in 0..requests {
        let (cell, connector) = (cell.clone(), connector.clone());
        set.spawn(async move { (request, generation(client(&cell, &connector).await)) });
    }
    let mut results = ::std::vec![None; requests];
    while let Some(done) = bounded(500, "the callers", set.join_next()).await {
        match done {
            Ok((request, got)) => results[request] = got,
            Err(error) => ::std::panic!("crabrix check: a caller did not complete: {error}"),
        }
    }
    (results, connector.attempts.load(Ordering::SeqCst))
}

pub fn run() {
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        let (results, attempts) = callers(5, 1).await;
        ::std::assert_eq!(
            results,
            [None, Some(2), Some(2), Some(2), Some(2)],
            "crabrix check: the first caller gets the refusal, every other caller the one client from the retry"
        );
        ::std::assert_eq!(
            attempts, 2,
            "crabrix check: one failed attempt, then exactly one more: callers must not connect in parallel"
        );

        let (results, attempts) = callers(4, 0).await;
        ::std::assert!(
            results == [Some(1); 4] && attempts == 1,
            "crabrix check: concurrent callers must share one connection, got {results:?} after {attempts} attempts"
        );

        let (results, attempts) = callers(3, 2).await;
        ::std::assert!(
            results == [None, None, Some(3)] && attempts == 3,
            "crabrix check: each refusal must reach only its own caller and the next caller must try again, got {results:?}"
        );

        let cell = OnceCell::new();
        let refused_once = connector(1);
        let first = generation(bounded(100, "client", client(&cell, &refused_once)).await);
        ::std::assert!(
            first.is_none() && cell.get().is_none(),
            "crabrix check: a failed attempt must reach its caller as Err and must not be stored"
        );
        let second = generation(bounded(100, "client", client(&cell, &refused_once)).await);
        let third = generation(bounded(100, "client", client(&cell, &refused_once)).await);
        ::std::assert!(
            second == Some(2) && third == Some(2) && refused_once.attempts.load(Ordering::SeqCst) == 2,
            "crabrix check: after a refusal the next call connects once, later calls reuse the stored client"
        );
        ::std::assert!(
            cell.get().is_some_and(|client| client.generation == 2),
            "crabrix check: the client must be stored in the cell"
        );
    });
    println!("tokio-once-cell-init: verified");
}
