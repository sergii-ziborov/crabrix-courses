//! Crabrix check for `tokio-runtime-block-on` (cargo-harness-v1).
//! Runs after the learner's `main` and calls the lab's own items.
use super::*;
use ::std::sync::Arc;
use ::std::sync::atomic::{AtomicBool, Ordering};
use ::tokio::runtime::RuntimeFlavor;
use ::tokio::task::yield_now;

/// The order a current-thread runtime really produces for `scenario`.
const ORDER: [&str; 4] = [
    "main: spawned",
    "task: runs",
    "main: resumed",
    "main: joined",
];

pub fn run() {
    let runtime = build_runtime();
    ::std::assert!(
        ::std::matches!(
            runtime.handle().runtime_flavor(),
            RuntimeFlavor::CurrentThread
        ),
        "crabrix check: build_runtime must build a current-thread runtime"
    );
    ::std::assert_eq!(
        runtime.block_on(async { 7 }),
        7,
        "crabrix check: block_on must return the output of its future"
    );

    // On this runtime a spawned task runs only once block_on's future yields.
    let (before, after) = runtime.block_on(async {
        let ran = Arc::new(AtomicBool::new(false));
        let flag = ran.clone();
        let task = ::tokio::spawn(async move { flag.store(true, Ordering::SeqCst) });
        let before = ran.load(Ordering::SeqCst);
        yield_now().await;
        let after = ran.load(Ordering::SeqCst);
        let _ = task.await;
        (before, after)
    });
    ::std::assert!(
        !before && after,
        "crabrix check: a spawned task must run only after block_on's future yields"
    );

    let trace = Trace::default();
    let value = runtime.block_on(scenario(trace.clone()));
    let events = trace.lock().unwrap().clone();
    ::std::assert_eq!(value, 42, "crabrix check: scenario must return 42");
    ::std::assert_eq!(
        events,
        ORDER,
        "crabrix check: the scenario logged its events in another order"
    );
    ::std::assert_eq!(
        EXPECTED,
        ORDER,
        "crabrix check: EXPECTED is not the order the scheduler produces"
    );
    println!("tokio-runtime-block-on: verified");
}
