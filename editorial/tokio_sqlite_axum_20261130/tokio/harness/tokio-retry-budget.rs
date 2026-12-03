//! Crabrix check for `tokio-retry-budget` (cargo-harness-v1).
//! Runs after the learner's `main` and calls the lab's own items.
use super::*;
use ::std::future::{Future, poll_fn};
use ::std::sync::Arc;
use ::std::sync::atomic::Ordering;
use ::std::task::Poll;
use ::tokio::runtime::Builder;
use ::tokio::sync::Semaphore;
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

/// A call's outcome as plain values: `Err(None)` is `Fatal`, `Err(Some(n))` is
/// `GaveUp { attempts: n }`.
fn plain(result: Result<u32, CallError>) -> Result<u32, Option<u32>> {
    match result {
        Ok(value) => Ok(value),
        Err(CallError::Fatal) => Err(None),
        Err(CallError::GaveUp { attempts }) => Err(Some(attempts)),
    }
}

async fn call(service: &Service, budget: &Semaphore) -> Result<u32, Option<u32>> {
    plain(bounded(200, "call_with_retry", call_with_retry(service, budget)).await)
}

fn attempts(service: &Service) -> usize {
    service.attempts.load(Ordering::SeqCst)
}

pub fn run() {
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        let service = Service::scripted(::std::vec![Err(Failure::Fatal)]);
        let budget = Semaphore::new(5);
        ::std::assert!(
            call(&service, &budget).await == Err(None)
                && attempts(&service) == 1
                && budget.available_permits() == 5,
            "crabrix check: a Fatal failure must return CallError::Fatal after one attempt and spend no budget"
        );

        let service = Service::scripted(::std::vec![Err(Failure::Transient), Ok(9)]);
        let budget = Semaphore::new(2);
        ::std::assert!(
            call(&service, &budget).await == Ok(9) && attempts(&service) == 2,
            "crabrix check: a Transient failure must be retried"
        );
        ::std::assert_eq!(
            budget.available_permits(),
            1,
            "crabrix check: each retry must spend one permit for good (forget it)"
        );

        let service = Service::default();
        let budget = Semaphore::new(100);
        ::std::assert!(
            call(&service, &budget).await == Err(Some(3))
                && attempts(&service) == 3
                && budget.available_permits() == 98,
            "crabrix check: a call must give up after 3 attempts in total, having spent 2 retries"
        );

        let service = Service::default();
        let budget = Semaphore::new(0);
        ::std::assert!(
            call(&service, &budget).await == Err(Some(1)) && attempts(&service) == 1,
            "crabrix check: with an empty budget a call gets one attempt"
        );

        let service = Service::scripted(::std::vec![
            Err(Failure::Transient),
            Ok(1),
            Err(Failure::Fatal),
            Err(Failure::Transient),
            Err(Failure::Transient),
            Err(Failure::Transient),
            Err(Failure::Transient),
            Ok(4),
            Err(Failure::Transient),
            Ok(6),
        ]);
        let budget = Semaphore::new(4);
        let mut results = Vec::new();
        for _ in 0..6 {
            results.push(call(&service, &budget).await);
        }
        ::std::assert_eq!(
            results,
            [Ok(1), Err(None), Err(Some(3)), Ok(4), Err(Some(1)), Ok(6)],
            "crabrix check: six calls sharing a budget of four (Err(None) = Fatal, Err(Some(n)) = GaveUp after n)"
        );
        ::std::assert!(
            attempts(&service) == 10 && budget.available_permits() == 0,
            "crabrix check: the six calls must make 10 attempts and spend the whole budget"
        );

        // An outage: six concurrent callers share a budget of three.
        let service = Arc::new(Service::default());
        let budget = Arc::new(Semaphore::new(3));
        let mut set = JoinSet::new();
        for _ in 0..6 {
            let (service, budget) = (service.clone(), budget.clone());
            set.spawn(async move { plain(call_with_retry(&service, &budget).await) });
        }
        while let Some(done) = bounded(1_000, "the callers during an outage", set.join_next()).await {
            ::std::assert!(
                ::std::matches!(done, Ok(Err(Some(_)))),
                "crabrix check: every caller in an outage must give up"
            );
        }
        ::std::assert_eq!(
            attempts(&service),
            9,
            "crabrix check: the budget must cap retries during an outage (6 first attempts + 3 retries)"
        );
    });
    println!("tokio-retry-budget: verified");
}
