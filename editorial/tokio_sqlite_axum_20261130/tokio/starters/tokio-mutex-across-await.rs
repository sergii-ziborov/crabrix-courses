//! Lab: five deposits run at once. Each one reads the balance, awaits an
//! audit, then writes the new balance. Nothing may be lost.
//! Run: cargo run    Tests: cargo test
use std::sync::Arc;
use tokio::runtime::Builder;
use tokio::sync::Mutex;
use tokio::task::{JoinSet, yield_now};

#[derive(Debug, Default)]
struct Ledger {
    balance: u64,
    history: Vec<u32>,
}

/// Counts calls. The critical section has no `.await`, so the standard
/// library's mutex is the right tool: cheap, and released at once.
#[derive(Debug, Default)]
struct Calls {
    deposits: std::sync::Mutex<u32>,
}

impl Calls {
    fn record(&self) {
        *self.deposits.lock().unwrap() += 1;
    }
}

/// A remote check that takes two scheduler turns and returns the
/// approved new balance.
async fn audit(balance: u64, amount: u64) -> u64 {
    yield_now().await;
    yield_now().await;
    balance + amount
}

/// The bug to understand: the guard is dropped before the audit, so
/// every deposit reads the same old balance and the last write wins.
async fn deposit_racy(ledger: Arc<Mutex<Ledger>>, calls: Arc<Calls>, id: u32, amount: u64) {
    calls.record();
    let balance = ledger.lock().await.balance;
    let approved = audit(balance, amount).await;
    let mut guard = ledger.lock().await;
    guard.balance = approved;
    guard.history.push(id);
}

/// TODO: make the deposit safe. Record the call, then read the balance,
/// await `audit(balance, amount)` and write the approved balance and the
/// deposit `id` into `history`, all as ONE critical section: hold the
/// `tokio::sync::Mutex` guard across the `.await` (compare `deposit_racy`).
async fn deposit(ledger: Arc<Mutex<Ledger>>, calls: Arc<Calls>, id: u32, amount: u64) {
    calls.record();
    todo!(
        "deposit {amount} as #{id} into a ledger shared by {} tasks",
        Arc::strong_count(&ledger)
    )
}

async fn run(racy: bool, amounts: &[u64]) -> (Ledger, u32) {
    let ledger = Arc::new(Mutex::new(Ledger::default()));
    let calls = Arc::new(Calls::default());
    let mut set = JoinSet::new();
    for (id, &amount) in (1..).zip(amounts) {
        let (ledger, calls) = (ledger.clone(), calls.clone());
        if racy {
            set.spawn(deposit_racy(ledger, calls, id, amount));
        } else {
            set.spawn(deposit(ledger, calls, id, amount));
        }
    }
    while let Some(done) = set.join_next().await {
        done.unwrap();
    }
    let ledger = Arc::try_unwrap(ledger).unwrap().into_inner();
    let calls = *calls.deposits.lock().unwrap();
    (ledger, calls)
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let amounts = [10; 5];
    let (racy, _) = runtime.block_on(run(true, &amounts));
    println!("racy: balance {} after 5 deposits of 10", racy.balance);
    assert_eq!(racy.balance, 10, "the racy version loses four deposits");
    let (ledger, calls) = runtime.block_on(run(false, &amounts));
    println!(
        "yours: balance {}, history {:?}",
        ledger.balance, ledger.history
    );
    assert_eq!(ledger.balance, 50, "a deposit was lost");
    assert_eq!(
        ledger.history,
        [1, 2, 3, 4, 5],
        "deposits apply in arrival order"
    );
    assert_eq!(calls, 5);
    println!("tokio-mutex-across-await: ok balance={}", ledger.balance);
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
    fn concurrent_deposits_all_count() {
        let (ledger, calls) = block_on(run(false, &[5, 7, 11]));
        assert_eq!((ledger.balance, calls), (23, 3));
    }

    #[test]
    fn a_held_guard_makes_others_wait_their_turn() {
        let (ledger, _) = block_on(run(false, &[1, 2, 3, 4]));
        assert_eq!(ledger.history, [1, 2, 3, 4]);
    }

    #[test]
    fn std_mutex_counts_without_any_await() {
        let calls = Calls::default();
        calls.record();
        calls.record();
        assert_eq!(*calls.deposits.lock().unwrap(), 2);
    }
}
