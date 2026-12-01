//! Lab: retry transient failures, never fatal ones, at most three attempts
//! per call, and never more retries than a shared budget allows.
//! Run: cargo run    Tests: cargo test
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::runtime::Builder;
use tokio::sync::Semaphore;
use tokio::task::{JoinSet, yield_now};

use Failure::{Fatal, Transient};

const MAX_ATTEMPTS: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Failure {
    /// Worth another attempt: overloaded, connection reset.
    Transient,
    /// Retrying cannot help: invalid request, not found.
    Fatal,
}

#[derive(Debug, PartialEq)]
enum CallError {
    Fatal,
    GaveUp { attempts: u32 },
}

/// A dependency that answers from a script, then fails transiently forever.
#[derive(Default)]
struct Service {
    script: Mutex<VecDeque<Result<u32, Failure>>>,
    attempts: AtomicUsize,
}

impl Service {
    fn scripted(script: Vec<Result<u32, Failure>>) -> Self {
        Service {
            script: Mutex::new(script.into()),
            attempts: AtomicUsize::new(0),
        }
    }

    async fn call(&self) -> Result<u32, Failure> {
        self.attempts.fetch_add(1, Ordering::SeqCst);
        yield_now().await;
        let next = self.script.lock().unwrap().pop_front();
        next.unwrap_or(Err(Failure::Transient))
    }
}

/// Back off before retry number `retry` (1, 2, ...): 1, 2, 4 ... turns.
/// On a desktop this would be `tokio::time::sleep` with jitter.
async fn back_off(retry: u32) {
    for _ in 0..1u32 << (retry - 1) {
        yield_now().await;
    }
}

/// Call `service`, retrying only `Transient` failures, at most
/// `MAX_ATTEMPTS` attempts in total. Each retry spends one permit from
/// `budget` (`try_acquire` + `forget`); with no permit left, give up.
async fn call_with_retry(service: &Service, budget: &Semaphore) -> Result<u32, CallError> {
    let mut attempts = 0;
    loop {
        attempts += 1;
        match service.call().await {
            Ok(value) => return Ok(value),
            Err(Failure::Fatal) => return Err(CallError::Fatal),
            Err(Failure::Transient) => {
                if attempts == MAX_ATTEMPTS {
                    return Err(CallError::GaveUp { attempts });
                }
                let Ok(permit) = budget.try_acquire() else {
                    return Err(CallError::GaveUp { attempts });
                };
                permit.forget();
                back_off(attempts).await;
            }
        }
    }
}

/// Six calls in a row against one scripted service and a budget of four.
async fn mixed_calls() -> (Vec<Result<u32, CallError>>, usize) {
    let service = Service::scripted(vec![
        Err(Transient),
        Ok(1),      // call 1: one retry
        Err(Fatal), // call 2: no retry
        Err(Transient),
        Err(Transient),
        Err(Transient), // call 3: three attempts, gives up
        Err(Transient),
        Ok(4),          // call 4: one retry; budget now empty
        Err(Transient), // call 5: no budget left
        Ok(6),          // call 6: first attempt succeeds
    ]);
    let budget = Semaphore::new(4);
    let mut results = Vec::new();
    for _ in 0..6 {
        results.push(call_with_retry(&service, &budget).await);
    }
    (results, service.attempts.load(Ordering::SeqCst))
}

/// An outage: `callers` concurrent calls, every attempt fails.
async fn outage(callers: usize, budget: usize) -> usize {
    let service = Arc::new(Service::default());
    let budget = Arc::new(Semaphore::new(budget));
    let mut set = JoinSet::new();
    for _ in 0..callers {
        let (service, budget) = (service.clone(), budget.clone());
        set.spawn(async move { call_with_retry(&service, &budget).await });
    }
    while let Some(done) = set.join_next().await {
        assert!(matches!(done.unwrap(), Err(CallError::GaveUp { .. })));
    }
    service.attempts.load(Ordering::SeqCst)
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let (results, attempts) = runtime.block_on(mixed_calls());
    println!("results {results:?}, attempts {attempts}");
    assert_eq!(
        results,
        [
            Ok(1),
            Err(CallError::Fatal),
            Err(CallError::GaveUp { attempts: 3 }),
            Ok(4),
            Err(CallError::GaveUp { attempts: 1 }),
            Ok(6),
        ]
    );
    assert_eq!(attempts, 10);
    let storm = runtime.block_on(outage(6, 3));
    println!("outage: 6 callers made {storm} attempts (18 without a budget)");
    assert_eq!(storm, 9, "the budget caps retries during an outage");
    println!("tokio-retry-budget: ok attempts={attempts} outage={storm}");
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
    fn a_fatal_failure_is_never_retried() {
        let service = Service::scripted(vec![Err(Fatal)]);
        let budget = Semaphore::new(5);
        let result = block_on(call_with_retry(&service, &budget));
        assert_eq!(result, Err(CallError::Fatal));
        assert_eq!(service.attempts.load(Ordering::SeqCst), 1);
        assert_eq!(budget.available_permits(), 5);
    }

    #[test]
    fn attempts_stop_at_the_limit() {
        let service = Service::default();
        let result = block_on(call_with_retry(&service, &Semaphore::new(100)));
        assert_eq!(result, Err(CallError::GaveUp { attempts: 3 }));
    }

    #[test]
    fn an_empty_budget_means_one_attempt() {
        assert_eq!(block_on(outage(4, 0)), 4);
    }
}
