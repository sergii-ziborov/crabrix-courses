#!/usr/bin/env python3
"""Measure idle Tokio tasks versus idle OS threads; write bench/results.json.

    PATH=$HOME/.cargo/bin:$PATH python3 editorial/tokio_sqlite_axum_20261130/tokio/bench/run.py

Desktop only (macOS). Builds the release binary with --locked into a temporary
target directory, runs every configuration REPEATS times as a fresh process and
records each run plus the median of every numeric field. The lesson
`tokio-why-tokio` quotes the medians from results.json and nothing else.
"""

import json
import os
import platform
import statistics
import subprocess
import tempfile
from datetime import date
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPEATS = 5
CONFIGS = [
    ("tasks-current", 10_000), ("tasks-multi", 10_000),
    ("tasks-current", 100_000), ("tasks-multi", 100_000),
    ("tasks-current", 1_000_000),
    ("threads", 1_000), ("threads", 5_000), ("threads", 10_000),
]


def text(command):
    return subprocess.run(command, capture_output=True, text=True).stdout.strip()


def main() -> None:
    target = Path(tempfile.gettempdir()) / "tokio-idle-rss-target"
    env = dict(os.environ, CARGO_TARGET_DIR=str(target))
    subprocess.run(["cargo", "build", "--release", "--offline", "--locked", "--quiet"],
                   cwd=HERE, env=env, check=True)
    binary = target / "release" / "tokio-idle-rss"
    results = []
    for mode, n in CONFIGS:
        runs = [json.loads(text([str(binary), mode, str(n)])) for _ in range(REPEATS)]
        median = {key: statistics.median(run[key] for run in runs)
                  for key in ("alive", "rssBeforeKiB", "rssAfterKiB", "deltaKiB", "bytesPerUnit",
                              "spawnMillis")}
        errors = sorted({run["error"] for run in runs if run["error"]})
        results.append({"mode": mode, "requested": n, "median": median, "errors": errors, "runs": runs})
        print(f"{mode:14} {n:>9,}: alive {median['alive']:>9,.0f}  +{median['deltaKiB'] / 1024:7.1f} MiB  "
              f"{median['bytesPerUnit']:>8,.0f} B/unit  spawn {median['spawnMillis']:.1f} ms"
              + (f"  ({errors[0]})" if errors else ""), flush=True)
    report = {
        "date": date.today().isoformat(),
        "machine": {
            "cpu": text(["/usr/sbin/sysctl", "-n", "machdep.cpu.brand_string"]),
            "cores": int(text(["/usr/sbin/sysctl", "-n", "hw.ncpu"])),
            "memoryBytes": int(text(["/usr/sbin/sysctl", "-n", "hw.memsize"])),
            "os": f"macOS {platform.mac_ver()[0]}",
            "kern.num_taskthreads": int(text(["/usr/sbin/sysctl", "-n", "kern.num_taskthreads"])),
        },
        "toolchain": {"rustc": text(["rustc", "--version"]), "cargo": text(["cargo", "--version"])},
        "crate": "tokio 1.54.1, features rt + rt-multi-thread + sync, release profile",
        "method": (
            "One fresh process per run, REPEATS runs per configuration, medians reported. Each unit "
            "increments an AtomicUsize and then waits on one shared release signal: a tokio::sync::Notify "
            "for tasks (spawned with tokio::spawn, JoinHandles kept in a Vec), a Mutex+Condvar for threads "
            "(std::thread::Builder::spawn, Rust's default 2 MiB stack reservation). Resident set size is "
            "read with `ps -o rss=` for the process itself 300 ms after the runtime exists (tasks) or "
            "before any thread (threads), and again 300 ms after every unit has started. deltaKiB is the "
            "difference; bytesPerUnit divides it by the units alive. spawnMillis is the wall time from the "
            "first spawn until every unit has started. All units are then released and joined. "
            "tasks-current uses Builder::new_current_thread, tasks-multi Builder::new_multi_thread "
            "(one worker per core, as #[tokio::main] does)."
        ),
        "repeats": REPEATS,
        "results": results,
    }
    (HERE / "results.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
