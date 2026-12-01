//! Lab: request handlers read a shared config while an operator updates
//! it. Readers may overlap; nobody may ever see half an update.
//! Run: cargo run    Tests: cargo test
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::runtime::Builder;
use tokio::sync::RwLock;
use tokio::task::{JoinSet, yield_now};

/// Invariant: `limit == version * 100`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Config {
    version: u32,
    limit: u32,
}

/// Counts readers holding the lock right now, and the peak.
#[derive(Default)]
struct Gauge {
    now: AtomicUsize,
    peak: AtomicUsize,
}

/// A handler: hold a read guard for the whole request (`turns` turns), so
/// the config cannot change halfway through. Readers share the lock.
async fn handle_request(config: Arc<RwLock<Config>>, gauge: Arc<Gauge>, turns: u32) -> Config {
    let guard = config.read().await;
    let now = gauge.now.fetch_add(1, Ordering::SeqCst) + 1;
    gauge.peak.fetch_max(now, Ordering::SeqCst);
    for _ in 0..turns {
        yield_now().await;
    }
    gauge.now.fetch_sub(1, Ordering::SeqCst);
    *guard
}

/// Async validation of a new version (two turns).
async fn validate(version: u32) -> u32 {
    yield_now().await;
    yield_now().await;
    version * 100
}

/// TODO: apply version `version`: set `version` and set `limit` to
/// `validate(version).await`. Readers must see either the old config or
/// the new one, never `version` 2 with `limit` 100. Choose which guard
/// you need and how long to hold it.
async fn apply_update(config: Arc<RwLock<Config>>, version: u32) {
    todo!(
        "update to version {version}; {} handles share the config",
        Arc::strong_count(&config)
    )
}

/// Two long requests, then the update, then a late request that arrives
/// while the long requests still hold the lock and the writer waits.
async fn scenario() -> (Vec<Config>, Config, usize) {
    let config = Arc::new(RwLock::new(Config {
        version: 1,
        limit: 100,
    }));
    let gauge = Arc::new(Gauge::default());
    let mut early = JoinSet::new();
    for _ in 0..2 {
        early.spawn(handle_request(config.clone(), gauge.clone(), 8));
    }
    yield_now().await;
    let writer = tokio::spawn(apply_update(config.clone(), 2));
    for _ in 0..4 {
        yield_now().await;
    }
    let late = tokio::spawn(handle_request(config.clone(), gauge.clone(), 1));
    let mut seen = Vec::new();
    while let Some(done) = early.join_next().await {
        seen.push(done.unwrap());
    }
    writer.await.unwrap();
    let late = late.await.unwrap();
    (seen, late, gauge.peak.load(Ordering::SeqCst))
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let (early, late, peak) = runtime.block_on(scenario());
    println!("early readers saw {early:?}; late reader saw {late:?}; peak readers {peak}");
    for config in early.iter().chain([&late]) {
        assert_eq!(
            config.limit,
            config.version * 100,
            "a reader saw half an update"
        );
    }
    assert_eq!(peak, 2, "readers should share the lock");
    assert!(early.iter().all(|c| c.version == 1));
    assert_eq!(
        late.version, 2,
        "a late reader queues behind a waiting writer"
    );
    println!("tokio-rwlock-config: ok peak_readers={peak}");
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
    fn readers_overlap_and_see_whole_configs() {
        let (early, late, peak) = block_on(scenario());
        assert_eq!(peak, 2);
        assert_eq!(
            early,
            [Config {
                version: 1,
                limit: 100
            }; 2]
        );
        assert_eq!(
            late,
            Config {
                version: 2,
                limit: 200
            }
        );
    }

    #[test]
    fn an_update_is_complete_when_it_returns() {
        let config = block_on(async {
            let config = Arc::new(RwLock::new(Config {
                version: 1,
                limit: 100,
            }));
            apply_update(config.clone(), 7).await;
            *config.read().await
        });
        assert_eq!(
            config,
            Config {
                version: 7,
                limit: 700
            }
        );
    }
}
