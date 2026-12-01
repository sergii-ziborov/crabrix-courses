//! Resident memory of N idle Tokio tasks versus N idle OS threads.
//!
//!     tokio-idle-rss <mode> <n>
//!
//! mode: `tasks-current` (current-thread runtime), `tasks-multi` (the
//! multi-thread runtime `#[tokio::main]` builds by default) or `threads`
//! (`std::thread::Builder::spawn` with Rust's default stack size).
//!
//! Each unit starts, increments a counter and then waits for one shared
//! release signal: a `Notify` for tasks, a `Condvar` for threads. The process
//! reads its own resident set size with `ps -o rss=` once the runtime (or
//! nothing, for threads) exists, and again after every unit is parked. It
//! then releases and joins all units, so they were all alive when measured.
//! Output is one JSON line; run.py repeats it and takes medians.
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Notify;

fn rss_kib() -> u64 {
    let out = Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .expect("ps");
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .expect("rss")
}

fn settle() {
    std::thread::sleep(Duration::from_millis(300));
}

fn tasks(n: usize, multi: bool) -> String {
    let runtime = if multi {
        tokio::runtime::Builder::new_multi_thread().build().unwrap()
    } else {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
    };
    let started = Arc::new(AtomicUsize::new(0));
    let release = Arc::new(Notify::new());
    // Let the worker threads (if any) start before the baseline.
    runtime.block_on(async { tokio::task::yield_now().await });
    settle();
    let before = rss_kib();
    let clock = Instant::now();
    let (spawned, after) = runtime.block_on(async {
        let mut handles = Vec::with_capacity(n);
        for _ in 0..n {
            let started = started.clone();
            let release = release.clone();
            handles.push(tokio::spawn(async move {
                let wait = release.notified();
                started.fetch_add(1, Ordering::SeqCst);
                wait.await;
            }));
        }
        while started.load(Ordering::SeqCst) < n {
            tokio::task::yield_now().await;
        }
        let spawned = clock.elapsed();
        settle();
        let after = rss_kib();
        release.notify_waiters();
        for handle in handles {
            handle.await.unwrap();
        }
        (spawned, after)
    });
    report(
        if multi {
            "tasks-multi"
        } else {
            "tasks-current"
        },
        n,
        n,
        before,
        after,
        spawned,
        None,
    )
}

fn threads(n: usize) -> String {
    let started = Arc::new(AtomicUsize::new(0));
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    settle();
    let before = rss_kib();
    let clock = Instant::now();
    let mut handles = Vec::with_capacity(n);
    let mut error = None;
    for _ in 0..n {
        let started = started.clone();
        let gate = gate.clone();
        let spawned = std::thread::Builder::new().spawn(move || {
            started.fetch_add(1, Ordering::SeqCst);
            let (open, wake) = &*gate;
            let mut open = open.lock().unwrap();
            while !*open {
                open = wake.wait(open).unwrap();
            }
        });
        match spawned {
            Ok(handle) => handles.push(handle),
            Err(e) => {
                error = Some(e.to_string());
                break;
            }
        }
    }
    let alive = handles.len();
    while started.load(Ordering::SeqCst) < alive {
        std::thread::yield_now();
    }
    let spawned = clock.elapsed();
    settle();
    let after = rss_kib();
    *gate.0.lock().unwrap() = true;
    gate.1.notify_all();
    for handle in handles {
        handle.join().unwrap();
    }
    report("threads", n, alive, before, after, spawned, error)
}

fn report(
    mode: &str,
    requested: usize,
    alive: usize,
    before: u64,
    after: u64,
    spawned: Duration,
    error: Option<String>,
) -> String {
    let delta = after.saturating_sub(before);
    let per_unit = if alive == 0 {
        0.0
    } else {
        delta as f64 * 1024.0 / alive as f64
    };
    let error = match error {
        Some(e) => format!("\"{}\"", e.replace('"', "'")),
        None => "null".to_string(),
    };
    format!(
        "{{\"mode\":\"{mode}\",\"requested\":{requested},\"alive\":{alive},\"rssBeforeKiB\":{before},\
         \"rssAfterKiB\":{after},\"deltaKiB\":{delta},\"bytesPerUnit\":{per_unit:.0},\
         \"spawnMillis\":{:.2},\"error\":{error}}}",
        spawned.as_secs_f64() * 1000.0
    )
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().expect("mode");
    let n: usize = args.next().expect("n").parse().expect("n");
    let line = match mode.as_str() {
        "tasks-current" => tasks(n, false),
        "tasks-multi" => tasks(n, true),
        "threads" => threads(n),
        other => panic!("unknown mode {other}"),
    };
    println!("{line}");
}
