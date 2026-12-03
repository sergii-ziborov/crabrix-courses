//! Crabrix check for `tokio-rwlock-config` (cargo-harness-v1).
//! Runs after the learner's `main` and calls the lab's own items.
use super::*;
use ::std::future::{Future, poll_fn};
use ::std::sync::Arc;
use ::std::sync::atomic::Ordering;
use ::std::task::Poll;
use ::tokio::runtime::Builder;
use ::tokio::sync::RwLock;
use ::tokio::task::{JoinError, yield_now};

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

fn joined<T>(result: Result<T, JoinError>, what: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => ::std::panic!("crabrix check: {what} did not complete: {error}"),
    }
}

fn shared(version: u32) -> Arc<RwLock<Config>> {
    Arc::new(RwLock::new(Config {
        version,
        limit: version * 100,
    }))
}

fn whole(config: Config, version: u32, who: &str) {
    ::std::assert!(
        config.version == version && config.limit == version * 100,
        "crabrix check: {who} saw version {} with limit {}, expected version {version} with limit {}",
        config.version,
        config.limit,
        version * 100
    );
}

pub fn run() {
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        let config = shared(1);
        bounded(100, "apply_update", apply_update(config.clone(), 7)).await;
        let now = *bounded(10, "a read after apply_update", config.read()).await;
        whole(now, 7, "a read after apply_update(7)");

        // Look at the config every scheduler turn while the update runs.
        let config = shared(1);
        let update = ::tokio::spawn(apply_update(config.clone(), 2));
        let mut turns = 0;
        while !update.is_finished() {
            if let Ok(seen) = config.try_read() {
                ::std::assert_eq!(
                    seen.limit,
                    seen.version * 100,
                    "crabrix check: a reader saw half an update (version {}, limit {})",
                    seen.version,
                    seen.limit
                );
            }
            turns += 1;
            ::std::assert!(
                turns < 500,
                "crabrix check: apply_update was still running after 500 scheduler turns"
            );
            yield_now().await;
        }
        joined(update.await, "apply_update");
        let now = *bounded(10, "a read after the update", config.read()).await;
        whole(now, 2, "a read after apply_update(2)");

        // A request holds a read guard, and readers share it.
        let config = shared(1);
        let gauge = Arc::new(Gauge::default());
        let first = ::tokio::spawn(handle_request(config.clone(), gauge.clone(), 6));
        yield_now().await;
        ::std::assert!(
            config.try_read().is_ok(),
            "crabrix check: a request must hold a shared read guard, so other readers can still enter"
        );
        let second = ::tokio::spawn(handle_request(config.clone(), gauge.clone(), 2));
        whole(
            joined(bounded(100, "a request", first).await, "a request"),
            1,
            "a request",
        );
        whole(
            joined(bounded(100, "a request", second).await, "a request"),
            1,
            "a request",
        );
        ::std::assert_eq!(
            gauge.peak.load(Ordering::SeqCst),
            2,
            "crabrix check: two overlapping requests must hold the read lock at the same time"
        );

        // Long requests, a waiting writer, then a late request that queues behind it.
        let config = shared(1);
        let gauge = Arc::new(Gauge::default());
        let early: Vec<_> = (0..2)
            .map(|_| ::tokio::spawn(handle_request(config.clone(), gauge.clone(), 8)))
            .collect();
        yield_now().await;
        let writer = ::tokio::spawn(apply_update(config.clone(), 2));
        for _ in 0..4 {
            yield_now().await;
        }
        let late = ::tokio::spawn(handle_request(config.clone(), gauge.clone(), 1));
        for request in early {
            whole(
                joined(bounded(200, "an early request", request).await, "an early request"),
                1,
                "an early request",
            );
        }
        joined(bounded(200, "the writer", writer).await, "the writer");
        whole(
            joined(bounded(200, "the late request", late).await, "the late request"),
            2,
            "a request that arrived while the writer waited",
        );
    });
    println!("tokio-rwlock-config: verified");
}
