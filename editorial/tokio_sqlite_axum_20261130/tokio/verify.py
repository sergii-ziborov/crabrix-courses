#!/usr/bin/env python3
"""Build and run every Tokio lab and lesson example; write verification.json.

    PATH=$HOME/.cargo/bin:$PATH python3 editorial/tokio_sqlite_axum_20261130/tokio/verify.py

For each Cargo lab, using the exact shipped Cargo.toml and Cargo.lock (--locked):
- the reference solution must run natively and print `<id>: ok`, pass `cargo test`,
  build for wasm32-wasip1 and print the same success line under a WASI runtime;
- the shipped starter must compile, must NOT print the success line (native and wasm)
  and must fail `cargo test`;
- each mutant (a plausible wrong solution) must compile and must not print it;
- Cargo.lock must be byte-identical after every build; sources must pass rustfmt.
Every lesson's exampleCode is compiled and run as well: device-profile examples
natively and as wasm, the desktop-only example with tokio's full feature set.
The WASI runtime is wasmtime when installed, otherwise Node's built-in node:wasi.
"""

import hashlib
import json
import platform
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COURSE = REPO / "courses" / "tokio"
TIMEOUT = 90

MUTANTS = {
    "tokio-runtime-block-on": [
        ("wrong prediction: main resumes before the task runs",
         '    "task: runs",\n    "main: resumed",', '    "main: resumed",\n    "task: runs",'),
    ],
    "tokio-task-handles": [
        ("cancellations not counted",
         "Err(error) if error.is_cancelled() => cancelled += 1,",
         "Err(error) if error.is_cancelled() => {}"),
    ],
    "tokio-bounded-channel": [
        ("queued reports free slots", "tx.max_capacity() - tx.capacity()", "tx.capacity()"),
        ("drain without close (waits for a live sender)", "    rx.close();\n", ""),
    ],
    "tokio-measure-backpressure": [
        ("waits not counted", "            stats.full += 1;\n", ""),
    ],
    "tokio-semaphore-concurrency": [
        ("one job holds both permits", "limit.clone().acquire_owned().await",
         "limit.clone().acquire_many_owned(2).await"),
    ],
    "tokio-joinset-failures": [
        ("keeps waiting for the others after an error", "                    set.abort_all();\n", ""),
        ("returns at the first error without draining",
         "                    report.failed = Some((names[&id], error));\n                    set.abort_all();\n",
         "                    report.failed = Some((names[&id], error));\n                    return report;\n"),
    ],
    "tokio-channel-batching": [
        ("buffer never cleared", "        buffer.clear();\n", ""),
        ("limit ignored", "rx.recv_many(&mut buffer, limit)", "rx.recv_many(&mut buffer, 64)"),
        ("only full batches are written",
         "        store.write(&buffer).await;\n        buffer.clear();\n",
         "        if buffer.len() >= limit {\n            store.write(&buffer).await;\n            buffer.clear();\n        }\n"),
        ("a short batch treated as the end of the stream",
         "    while rx.recv_many(&mut buffer, limit).await > 0 {\n        store.write(&buffer).await;\n        buffer.clear();\n    }\n",
         "    loop {\n        let n = rx.recv_many(&mut buffer, limit).await;\n        store.write(&buffer).await;\n"
         "        buffer.clear();\n        if n < limit {\n            break;\n        }\n    }\n"),
    ],
    "tokio-watch-shutdown": [
        ("returns on stop without draining",
         "    while let Some(message) = rx.recv().await {\n        done.push(message);\n    }\n", ""),
        ("drains without closing", "    rx.close();\n    while let Some(message)",
         "    while let Some(message)"),
    ],
    "tokio-cancel-safety": [],
    "tokio-mutex-across-await": [
        ("guard dropped before the audit",
         "    let mut guard = ledger.lock().await;\n    guard.balance = audit(guard.balance, amount).await;\n",
         "    let balance = ledger.lock().await.balance;\n    let approved = audit(balance, amount).await;\n"
         "    let mut guard = ledger.lock().await;\n    guard.balance = approved;\n"),
        ("skips the deposit when the lock is busy",
         "    let mut guard = ledger.lock().await;\n    guard.balance = audit(guard.balance, amount).await;\n    guard.history.push(id);\n",
         "    if let Ok(mut guard) = ledger.try_lock() {\n        guard.balance = audit(guard.balance, amount).await;\n"
         "        guard.history.push(id);\n    }\n"),
    ],
    "tokio-rwlock-config": [
        ("update split into two write sections",
         "    let mut guard = config.write().await;\n    guard.version = version;\n    guard.limit = validate(version).await;\n",
         "    config.write().await.version = version;\n    let limit = validate(version).await;\n"
         "    config.write().await.limit = limit;\n"),
        ("handlers take the exclusive lock", "    let guard = config.read().await;\n",
         "    let guard = config.write().await;\n"),
    ],
    "tokio-notify-wakeups": [
        ("waits before checking the list",
         "        loop {\n            if let Some(job)",
         "        loop {\n            self.wake.notified().await;\n            if let Some(job)"),
        ("gives up when the list is momentarily empty",
         "            self.wake.notified().await;\n        }\n", "            return None;\n        }\n"),
        ("closed flag checked before the list",
         "            if let Some(job) = self.queue.lock().unwrap().pop_front() {\n                return Some(job);\n            }\n"
         "            if self.closed.load(Ordering::SeqCst) {\n                return None;\n            }\n",
         "            if self.closed.load(Ordering::SeqCst) {\n                return None;\n            }\n"
         "            if let Some(job) = self.queue.lock().unwrap().pop_front() {\n                return Some(job);\n            }\n"),
    ],
    "tokio-once-cell-init": [
        ("checks, then connects (stampede)",
         "    cell.get_or_try_init(|| connector.connect()).await.cloned()\n",
         "    if let Some(client) = cell.get() {\n        return Ok(client.clone());\n    }\n"
         "    let client = connector.connect().await?;\n    let _ = cell.set(client.clone());\n    Ok(client)\n"),
        ("unwraps inside get_or_init",
         "    cell.get_or_try_init(|| connector.connect()).await.cloned()\n",
         "    Ok(cell\n        .get_or_init(|| async { connector.connect().await.unwrap() })\n        .await\n        .clone())\n"),
    ],
    "tokio-broadcast-fanout": [
        ("lag treated as the end of the stream",
         "            Err(RecvError::Lagged(skipped)) => seen.skipped += skipped,\n            Err(RecvError::Closed) => return seen,\n",
         "            Err(_) => return seen,\n"),
        ("skipped messages not counted",
         "            Err(RecvError::Lagged(skipped)) => seen.skipped += skipped,\n",
         "            Err(RecvError::Lagged(_)) => {}\n"),
    ],
    "tokio-worker-pool": [
        ("guard held while processing", "        let next = jobs.lock().await.recv().await;\n",
         "        let mut queue = jobs.lock().await;\n        let next = queue.recv().await;\n"),
        ("the original result Sender is kept", "    drop(result_tx);\n", ""),
    ],
    "tokio-retry-budget": [
        ("every failure retried",
         "            Err(Failure::Fatal) => return Err(CallError::Fatal),\n            Err(Failure::Transient) => {\n",
         "            Err(_) => {\n"),
        ("budget ignored",
         "                let Ok(permit) = budget.try_acquire() else {\n                    return Err(CallError::GaveUp { attempts });\n"
         "                };\n                permit.forget();\n", ""),
        ("permit returned instead of spent", "                permit.forget();\n", ""),
        ("one attempt too many", "                if attempts == MAX_ATTEMPTS {\n", "                if attempts > MAX_ATTEMPTS {\n"),
    ],
    "tokio-blocking-in-async": [
        ("chunks without yielding",
         "        acc = part.iter().fold(acc, |acc, &v| mix(acc, v));\n        yield_now().await;\n",
         "        acc = part.iter().fold(acc, |acc, &v| mix(acc, v));\n"),
    ],
    "tokio-oneshot-reply": [
        ("unwraps a reply nobody waits for",
         "                total += amount;\n                let _ = reply.send(total);",
         "                total += amount;\n                reply.send(total).unwrap();"),
    ],
    "tokio-stuck-task-debugging": [],
    "tokio-producer-consumer-lab": [
        ("shutdown without close", "    rx.close();\n    while let Some(item)", "    while let Some(item)"),
        ("refused item counted as accepted",
         "                report.refused = Some(item);\n",
         "                report.refused = Some(item);\n                report.accepted.push(item);\n"),
        ("in-flight jobs not joined",
         "    while let Some(done) = jobs.join_next().await {\n        report.processed.push(done.unwrap());\n    }\n",
         ""),
    ],
}

DESKTOP_EXAMPLES = {"tokio-desktop-runtime"}


def run(command, cwd, timeout=TIMEOUT):
    try:
        done = subprocess.run(command, cwd=cwd, capture_output=True, text=True, timeout=timeout)
        return {"exit": done.returncode, "stdout": done.stdout, "stderr": done.stderr, "timedOut": False}
    except subprocess.TimeoutExpired as error:
        out = error.stdout.decode() if isinstance(error.stdout, bytes) else (error.stdout or "")
        return {"exit": None, "stdout": out, "stderr": "", "timedOut": True}


def tail(text, lines=12):
    return "\n".join(text.strip().splitlines()[-lines:])


def wasi_command(module: Path):
    if shutil.which("wasmtime"):
        return ["wasmtime", "run", str(module)], "wasmtime"
    runner = Path(tempfile.gettempdir()) / "crabrix-run-wasi.mjs"
    runner.write_text(
        "import { readFile } from 'node:fs/promises';\n"
        "import { WASI } from 'node:wasi';\n"
        "const wasi = new WASI({ version: 'preview1', args: [process.argv[2]], env: {}, returnOnExit: true });\n"
        "const module = await WebAssembly.compile(await readFile(process.argv[2]));\n"
        "const instance = await WebAssembly.instantiate(module, wasi.getImportObject());\n"
        "let code = 0;\n"
        "try { code = wasi.start(instance); } catch (error) { console.error('trap: ' + error.message); code = 134; }\n"
        "process.exitCode = code;\n")
    return ["node", "--no-warnings", str(runner), str(module)], "node:wasi " + subprocess.run(
        ["node", "--version"], capture_output=True, text=True).stdout.strip()


def project_copy(lid: str, source: str, root: Path, target: Path) -> Path:
    folder = root / lid
    if folder.exists():
        shutil.rmtree(folder)
    (folder / "src").mkdir(parents=True)
    for name in ("Cargo.toml", "Cargo.lock"):
        shutil.copy(COURSE / "projects" / lid / name, folder / name)
    (folder / "src" / "main.rs").write_text(source)
    (folder / ".cargo").mkdir()
    (folder / ".cargo" / "config.toml").write_text(f'[build]\ntarget-dir = "{target}"\n')
    return folder


def native_run(folder: Path, marker: str):
    result = run(["cargo", "run", "--offline", "--locked", "--quiet"], folder)
    return {"exit": result["exit"], "timedOut": result["timedOut"],
            "printedSuccess": marker in result["stdout"], "stdoutTail": tail(result["stdout"]),
            "stderrTail": tail(result["stderr"], 4)}


def native_test(folder: Path):
    result = run(["cargo", "test", "--offline", "--locked", "--quiet"], folder, timeout=180)
    summary = [line for line in result["stdout"].splitlines() if line.startswith("test result:")]
    return {"exit": result["exit"], "timedOut": result["timedOut"], "passed": result["exit"] == 0,
            "summary": summary[-1] if summary else tail(result["stderr"], 3)}


def wasm_run(folder: Path, target: Path, binary: str, marker: str):
    build = run(["cargo", "build", "--offline", "--locked", "--quiet", "--target", "wasm32-wasip1"], folder, timeout=180)
    if build["exit"] != 0:
        return {"built": False, "stderrTail": tail(build["stderr"])}
    command, _ = wasi_command(target / "wasm32-wasip1" / "debug" / f"{binary}.wasm")
    result = run(command, folder)
    return {"built": True, "exit": result["exit"], "timedOut": result["timedOut"],
            "printedSuccess": marker in result["stdout"], "stdoutTail": tail(result["stdout"])}


def rustfmt_clean(source: str, scratch: Path) -> bool:
    path = scratch / "fmt_check.rs"
    path.write_text(source)
    return subprocess.run(["rustfmt", "--edition", "2024", "--check", str(path)],
                          capture_output=True).returncode == 0


def verify_lab(lid: str, root: Path, target: Path) -> dict:
    marker = f"{lid}: ok"
    starter = (HERE / "starters" / f"{lid}.rs").read_text()
    solution = (HERE / "solutions" / f"{lid}.rs").read_text()
    shipped = (COURSE / "projects" / lid / "src" / "main.rs").read_text()
    lock = (COURSE / "projects" / lid / "Cargo.lock").read_bytes()
    manifest = (COURSE / "projects" / lid / "Cargo.toml").read_text()
    record = {"id": lid, "marker": marker,
              "contractSHA256": hashlib.sha256(json.dumps(
                  {"starter": starter, "solution": solution, "mutants": MUTANTS[lid]},
                  sort_keys=True).encode()).hexdigest(),
              "starterIsShipped": starter == shipped,
              "manifestProfile": 'tokio={version="=1.54.1",default-features=false,features=["rt","sync"]}' in manifest,
              "rustfmtClean": {"starter": rustfmt_clean(starter, root), "solution": rustfmt_clean(solution, root)}}
    folder = project_copy(lid, solution, root, target)
    record["solution"] = {"native": native_run(folder, marker), "test": native_test(folder),
                          "wasm": wasm_run(folder, target, lid, marker)}
    record["solution"]["lockUnchanged"] = (folder / "Cargo.lock").read_bytes() == lock
    folder = project_copy(lid, starter, root, target)
    record["starter"] = {"native": native_run(folder, marker), "test": native_test(folder),
                         "wasm": wasm_run(folder, target, lid, marker)}
    record["starter"]["lockUnchanged"] = (folder / "Cargo.lock").read_bytes() == lock
    record["mutants"] = []
    for name, old, new in MUTANTS[lid]:
        assert solution.count(old) == 1, (lid, name)
        folder = project_copy(lid, solution.replace(old, new), root, target)
        outcome = native_run(folder, marker)
        compiled = not ("error[" in outcome["stderrTail"] or "could not compile" in outcome["stderrTail"])
        record["mutants"].append({"name": name, "compiled": compiled, **outcome})
    solution_ok = (record["solution"]["native"]["exit"] == 0 and record["solution"]["native"]["printedSuccess"]
                   and record["solution"]["test"]["passed"] and record["solution"]["wasm"].get("printedSuccess")
                   and record["solution"]["wasm"].get("exit") == 0)
    starter_rejected = (not record["starter"]["native"]["printedSuccess"]
                        and record["starter"]["wasm"].get("built")
                        and not record["starter"]["wasm"].get("printedSuccess")
                        and not record["starter"]["test"]["passed"])
    mutants_rejected = all(m["compiled"] and not m["printedSuccess"] for m in record["mutants"])
    record["passed"] = bool(solution_ok and starter_rejected and mutants_rejected and record["starterIsShipped"]
                            and record["manifestProfile"] and all(record["rustfmtClean"].values())
                            and record["solution"]["lockUnchanged"] and record["starter"]["lockUnchanged"])
    return record


def verify_examples(root: Path, target: Path) -> list:
    device = root / "examples-device"
    desktop = root / "examples-desktop"
    for folder in (device, desktop):
        if folder.exists():
            shutil.rmtree(folder)
        (folder / "src" / "bin").mkdir(parents=True)
        (folder / "src" / "main.rs").write_text("fn main() {}\n")
    (device / "Cargo.toml").write_text('[package]\nname="tokio-examples"\nversion="0.1.0"\nedition="2024"\n'
                                       '[dependencies]\ntokio={version="=1.54.1",default-features=false,features=["rt","sync"]}\n')
    (desktop / "Cargo.toml").write_text('[package]\nname="tokio-desktop-examples"\nversion="0.1.0"\nedition="2024"\n'
                                        '[dependencies]\ntokio={version="=1.54.1",features=["full"]}\n')
    results = []
    lessons = [json.loads(path.read_text()) for path in sorted((COURSE / "lessons").glob("*.json"))]
    for lesson in lessons:
        folder = desktop if lesson["id"] in DESKTOP_EXAMPLES else device
        (folder / "src" / "bin" / f"{lesson['id']}.rs").write_text(lesson["writing"]["exampleCode"])
    for folder in (device, desktop):
        if run(["cargo", "generate-lockfile", "--offline"], folder)["exit"] != 0:
            run(["cargo", "generate-lockfile"], folder, timeout=300)
    for lesson in lessons:
        desktop_only = lesson["id"] in DESKTOP_EXAMPLES
        folder = desktop if desktop_only else device
        native = run(["cargo", "run", "--offline", "--quiet", "--bin", lesson["id"]], folder, timeout=300)
        record = {"id": lesson["id"], "profile": "desktop tokio full" if desktop_only else "device rt+sync",
                  "native": {"exit": native["exit"], "stdout": native["stdout"]}}
        if not desktop_only:
            build = run(["cargo", "build", "--offline", "--quiet", "--target", "wasm32-wasip1",
                         "--bin", lesson["id"]], folder, timeout=300)
            command, _ = wasi_command(folder / "target" / "wasm32-wasip1" / "debug" / f"{lesson['id']}.wasm")
            wasm = run(command, folder) if build["exit"] == 0 else {"exit": None, "stdout": tail(build["stderr"])}
            record["wasm"] = {"exit": wasm["exit"], "stdout": wasm["stdout"]}
            record["passed"] = native["exit"] == 0 and wasm["exit"] == 0 and wasm["stdout"] == native["stdout"]
        else:
            record["passed"] = native["exit"] == 0
        results.append(record)
    return results


def version(command):
    return subprocess.run(command, capture_output=True, text=True).stdout.strip()


def main() -> None:
    labs = [lid for lid in MUTANTS]
    assert sorted(labs) == sorted(p.name for p in (COURSE / "projects").iterdir() if p.is_dir())
    with tempfile.TemporaryDirectory(prefix="crabrix-tokio-verify-") as temporary:
        root = Path(temporary)
        target = root / "target"
        records = []
        for lid in labs:
            record = verify_lab(lid, root, target)
            records.append(record)
            print(f"{lid}: {'passed' if record['passed'] else 'FAILED'}", flush=True)
        examples = verify_examples(root, target)
        for record in examples:
            print(f"example {record['id']}: {'passed' if record['passed'] else 'FAILED'}", flush=True)
    report = {
        "toolchain": {"rustc": version(["rustc", "--version"]), "cargo": version(["cargo", "--version"]),
                      "rustfmt": version(["rustfmt", "--version"]),
                      "wasiRuntime": wasi_command(Path("x.wasm"))[1],
                      "host": f"{platform.system()} {platform.machine()}"},
        "profile": 'tokio = { version = "=1.54.1", default-features = false, features = ["rt", "sync"] }',
        "labs": records, "examples": examples,
        "allPassed": all(r["passed"] for r in records) and all(r["passed"] for r in examples),
    }
    (HERE / "verification.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n")
    print("all passed" if report["allPassed"] else "FAILURES: see verification.json")
    sys.exit(0 if report["allPassed"] else 1)


if __name__ == "__main__":
    main()
