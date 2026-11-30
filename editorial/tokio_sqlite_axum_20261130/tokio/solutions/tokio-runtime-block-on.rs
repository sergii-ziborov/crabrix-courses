//! Lab: build the runtime by hand, then predict when a spawned task runs.
//! Run: cargo run    Tests: cargo test
use std::sync::{Arc, Mutex};
use tokio::runtime::{Builder, Runtime};

type Trace = Arc<Mutex<Vec<&'static str>>>;

const EXPECTED: [&str; 4] = [
    "main: spawned",
    "task: runs",
    "main: resumed",
    "main: joined",
];

/// A current-thread runtime. There is no `#[tokio::main]` in this
/// profile: you call the builder yourself.
fn build_runtime() -> Runtime {
    Builder::new_current_thread()
        .build()
        .expect("current-thread runtime")
}

fn log(trace: &Trace, event: &'static str) {
    trace.lock().unwrap().push(event);
}

async fn scenario(trace: Trace) -> u32 {
    let task_trace = trace.clone();
    let handle = tokio::spawn(async move {
        log(&task_trace, "task: runs");
        21
    });
    log(&trace, "main: spawned");
    tokio::task::yield_now().await;
    log(&trace, "main: resumed");
    let value = handle.await.unwrap();
    log(&trace, "main: joined");
    value * 2
}

fn main() {
    let runtime = build_runtime();
    let trace = Trace::default();
    let value = runtime.block_on(scenario(trace.clone()));
    let events = trace.lock().unwrap().clone();
    for event in &events {
        println!("{event}");
    }
    assert_eq!(value, 42);
    assert_eq!(
        events, EXPECTED,
        "your prediction differs from the scheduler"
    );
    println!("tokio-runtime-block-on: ok");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_on_returns_the_output_of_the_future() {
        assert_eq!(build_runtime().block_on(async { 7 }), 7);
    }

    #[test]
    fn spawned_task_runs_only_after_main_yields() {
        let trace = Trace::default();
        build_runtime().block_on(scenario(trace.clone()));
        assert_eq!(*trace.lock().unwrap(), EXPECTED);
    }
}
