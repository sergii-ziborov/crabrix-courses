//! Crabrix check for `tokio-mutex-across-await` (cargo-harness-v1).
//! Runs after the learner's `main` and calls the lab's own items.
use super::*;
use ::std::future::{Future, poll_fn};
use ::std::sync::Arc;
use ::std::task::Poll;
use ::tokio::runtime::Builder;
use ::tokio::sync::Mutex;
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

/// One learner `deposit` per amount, all spawned at once on the check's own ledger.
/// Returns (balance, history, recorded calls).
async fn deposits(amounts: &[u64]) -> (u64, Vec<u32>, u32) {
    let ledger = Arc::new(Mutex::new(Ledger::default()));
    let calls = Arc::new(Calls::default());
    let mut set = JoinSet::new();
    for (id, &amount) in (1..).zip(amounts) {
        set.spawn(deposit(ledger.clone(), calls.clone(), id, amount));
    }
    while let Some(done) = bounded(1_000, "the deposits", set.join_next()).await {
        if let Err(error) = done {
            ::std::panic!("crabrix check: a deposit did not complete: {error}");
        }
    }
    let guard = bounded(
        10,
        "the ledger lock after every deposit returned",
        ledger.lock(),
    )
    .await;
    let recorded = *calls.deposits.lock().unwrap();
    (guard.balance, guard.history.clone(), recorded)
}

pub fn run() {
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        let (balance, history, recorded) = deposits(&[10; 5]).await;
        ::std::assert_eq!(
            balance, 50,
            "crabrix check: five concurrent deposits of 10 must give 50: hold the guard across the audit"
        );
        ::std::assert_eq!(
            history,
            [1, 2, 3, 4, 5],
            "crabrix check: every deposit must be in the history, in arrival order"
        );
        ::std::assert_eq!(
            recorded, 5,
            "crabrix check: every deposit must record its call"
        );

        let (balance, history, recorded) = deposits(&[5, 7, 11]).await;
        ::std::assert!(
            balance == 23 && history == [1, 2, 3] && recorded == 3,
            "crabrix check: deposits of 5, 7 and 11 must give 23, got {balance} with history {history:?}"
        );

        let (balance, history, _) = deposits(&[4]).await;
        ::std::assert!(
            balance == 4 && history == [1],
            "crabrix check: a single deposit must apply once"
        );
    });
    println!("tokio-mutex-across-await: verified");
}
