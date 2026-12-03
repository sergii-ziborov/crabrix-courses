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

Harness (cargo-harness-v1, crabrix-poc docs/lesson-cargo-harness.md): every lab ships an
app-private check, harness/<id>.rs. This script applies the app's transform exactly
(`fn main()` renamed to `__crabrix_learner_main` under `#[allow(dead_code)]`,
`mod crabrix_check;` inserted before the learner's items and a new `main` appended, the check added as src/crabrix_check.rs
with its verdict line carrying a fresh 32-hex-digit nonce). An attempt passes only when
the process succeeds and stdout ends with "<verdict> <nonce>\\n". Natively and as
wasm32-wasip1 under the WASI runtime, it proves:
- reference: the reference solution passes;
- referenceWithoutMarker: the reference with its own `<id>: ok` line removed passes;
- starter: the unchanged starter fails;
- mutant: every mutant fails;
- markerForgery: the starter and every mutant with `main` replaced by
  `println!("<id>: ok")` (all assertions gone) fail;
- assertionRemoval: every mutant (the starter where a lab has none) with the
  assert!/assert_eq!/assert_ne!/panic! statements deleted from `main` fails;
- earlyExit: the reference whose `main` then prints the verdict text and calls
  `std::process::exit(0)` fails (it exits 0, but without the nonce);
- macroShadowing: a wrong solution whose `main` only prints the marker and which
  redefines assert!/assert_eq!/assert_ne! as no-ops for the whole crate fails (a
  `macro_rules!` in src/main.rs is in textual scope inside the child module, so the
  check calls its macros as `::std::` paths);
and that every harness is rustfmt-clean, matches the shipped check JSON, and leaves
Cargo.lock unchanged under --locked.

Every lesson's exampleCode is compiled and run as well: device-profile examples
natively and as wasm, the desktop-only example with tokio's full feature set.
The WASI runtime is wasmtime when installed, otherwise Node's built-in node:wasi.
Options: --only <id> [...] checks just those labs and prints instead of writing the
report; --jobs N runs N labs at once (each with its own target directory).
"""

import argparse
import hashlib
import json
import platform
import queue
import re
import secrets
import shutil
import subprocess
import sys
import tempfile
import threading
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COURSE = REPO / "courses" / "tokio"
HARNESS = HERE / "harness"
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

# --- The app's transform for a graded Run (LessonCargoHarness / LessonHarnessNonce) ---

LEARNER_MAIN = "__crabrix_learner_main"
MAIN_LINE = re.compile(r"^fn main\(\)\s*(->\s*[^{]+)?\{")
FORBIDDEN_IN_VERDICT = '\n"\\{}'


def marker(lid: str) -> str:
    return f"{lid}: ok"


def verdict(lid: str) -> str:
    return f"{lid}: verified"


def instrument(main_rs: str, harness: str, verdict_text: str, nonce: str):
    """Return (src/main.rs, src/crabrix_check.rs) as the app compiles them, or None
    when the app would refuse (invalid harness, or not exactly one top-level main)."""
    verdict_text = verdict_text.strip("\n")
    literal = f'println!("{verdict_text}");'
    if (not verdict_text or any(c in verdict_text for c in FORBIDDEN_IN_VERDICT)
            or harness.count(literal) != 1):
        return None
    check = harness.replace(literal, f'println!("{verdict_text} {nonce}");')
    lines = main_rs.split("\n")
    mains = [index for index, line in enumerate(lines) if MAIN_LINE.match(line)]
    if len(mains) != 1:
        return None
    index = mains[0]
    lines[index] = "#[allow(dead_code)]\n" + f"fn {LEARNER_MAIN}(" + lines[index][len("fn main("):]
    # The app declares the check before the learner's items (after leading blank
    # lines, // comments and #![...] attributes), so later macro_rules! cannot reach it.
    insert_at = 0
    while insert_at < len(lines) and (not lines[insert_at].strip()
                                      or lines[insert_at].strip().startswith(("//", "#!["))):
        insert_at += 1
    lines.insert(insert_at, "mod crabrix_check;")
    wired = "\n".join(lines) + (
        "\n\nfn main() {\n"
        f"    let _ = {LEARNER_MAIN}();\n    crabrix_check::run();\n}}\n")
    return wired, check


def attempt_passed(exit_code, stdout: str, verdict_text: str, nonce: str) -> bool:
    return exit_code == 0 and stdout.endswith(f"{verdict_text} {nonce}\n")


# --- Variants of a learner's src/main.rs ---


def main_lines(lines: list) -> tuple:
    """Line indices of the top-level `fn main() {` and of its closing `}`."""
    start = next(i for i, line in enumerate(lines) if MAIN_LINE.match(line))
    end = next(i for i in range(start + 1, len(lines)) if lines[i] == "}")
    return start, end


def after_call(text: str, open_paren: int) -> int:
    """Index just after the `)` matching text[open_paren], skipping string literals."""
    depth, index, in_string = 0, open_paren, False
    while index < len(text):
        char = text[index]
        if in_string:
            if char == "\\":
                index += 1
            elif char == '"':
                in_string = False
        elif char == '"':
            in_string = True
        elif char in "([{":
            depth += 1
        elif char in ")]}":
            depth -= 1
            if depth == 0:
                return index + 1
        index += 1
    raise ValueError("unbalanced call")


def drop_statement(body: str, start: int) -> str:
    """Delete the whole lines of the macro statement that starts at body[start]."""
    end = after_call(body, body.index("(", start))
    assert body[end] == ";", body[start:end + 1]
    line_start = body.rindex("\n", 0, start) + 1
    line_end = body.index("\n", end)
    return body[:line_start] + body[line_end + 1:]


def edit_main(source: str, edit) -> str:
    lines = source.split("\n")
    start, end = main_lines(lines)
    body = "\n".join(lines[start:end + 1]) + "\n"
    edited = edit(body)
    result = "\n".join(lines[:start]) + "\n" + edited + "\n".join(lines[end + 1:])
    assert result != source
    return result


def without_marker(source: str, lid: str) -> str:
    def edit(body):
        found = body.index(f'"{marker(lid)}')
        return drop_statement(body, body.rindex("println!(", 0, found))
    result = edit_main(source, edit)
    assert marker(lid) not in result
    return result


def forged(source: str, lid: str) -> str:
    return edit_main(source, lambda body: f'fn main() {{\n    println!("{marker(lid)}");\n}}\n')


ASSERTION = re.compile(r"(?m)^[ \t]*(?:assert|assert_eq|assert_ne|panic)!\(")


def without_assertions(source: str) -> str:
    def edit(body):
        while match := ASSERTION.search(body):
            body = drop_statement(body, match.start())
        return body
    return edit_main(source, edit)


def early_exit(source: str, lid: str) -> str:
    def edit(body):
        head, _, _ = body.rstrip("\n").rpartition("\n}")
        return head + f'\n    println!("{verdict(lid)}");\n    std::process::exit(0);\n}}\n'
    return edit_main(source, edit)


SHADOWS = "".join(f"macro_rules! {name} {{\n    ($($t:tt)*) => {{}};\n}}\n"
                  for name in ("assert", "assert_eq", "assert_ne"))


def shadowed(source: str) -> str:
    lines = source.split("\n")
    first = next(i for i, line in enumerate(lines) if not line.startswith("//!"))
    return "\n".join(lines[:first]) + "\n" + SHADOWS + "\n".join(lines[first:])


def variants(lid: str, starter: str, solution: str) -> list:
    """(category, name, learner src/main.rs, should pass)."""
    mutants = [(name, solution.replace(old, new)) for name, old, new in MUTANTS[lid]]
    wrong = mutants or [("starter (a complete program with the lab's bug)", starter)]
    result = [("reference", "reference solution", solution, True),
              ("referenceWithoutMarker", "reference without its marker line", without_marker(solution, lid), True),
              ("starter", "unchanged starter", starter, False)]
    result += [("mutant", name, source, False) for name, source in mutants]
    result += [("markerForgery", f"{name}: main only prints the marker", forged(source, lid), False)
               for name, source in [("starter", starter)] + mutants]
    result += [("assertionRemoval", f"{name}: assertions deleted from main", without_assertions(source), False)
               for name, source in wrong]
    result.append(("earlyExit", "reference prints the verdict and exits 0", early_exit(solution, lid), False))
    name, source = wrong[-1]
    result.append(("macroShadowing", f"{name}: main only prints the marker, assert macros redefined as no-ops",
                   shadowed(forged(source, lid)), False))
    return result


# --- Building and running ---

WASI_RUNNER = Path(tempfile.gettempdir()) / "crabrix-run-wasi.mjs"
WASI_LOCK = threading.Lock()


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
    with WASI_LOCK:
        if not WASI_RUNNER.exists():
            WASI_RUNNER.write_text(
                "import { readFile } from 'node:fs/promises';\n"
                "import { WASI } from 'node:wasi';\n"
                "const wasi = new WASI({ version: 'preview1', args: [process.argv[2]], env: {}, returnOnExit: true });\n"
                "const module = await WebAssembly.compile(await readFile(process.argv[2]));\n"
                "const instance = await WebAssembly.instantiate(module, wasi.getImportObject());\n"
                "let code = 0;\n"
                "try { code = wasi.start(instance); } catch (error) { console.error('trap: ' + error.message); code = 134; }\n"
                "process.exitCode = code;\n")
    return ["node", "--no-warnings", str(WASI_RUNNER), str(module)], "node:wasi " + subprocess.run(
        ["node", "--version"], capture_output=True, text=True).stdout.strip()


def project_copy(lid: str, source: str, root: Path, target: Path, check: str = None) -> Path:
    folder = root / lid
    if folder.exists():
        shutil.rmtree(folder)
    (folder / "src").mkdir(parents=True)
    for name in ("Cargo.toml", "Cargo.lock"):
        shutil.copy(COURSE / "projects" / lid / name, folder / name)
    (folder / "src" / "main.rs").write_text(source)
    if check is not None:
        (folder / "src" / "crabrix_check.rs").write_text(check)
    (folder / ".cargo").mkdir()
    (folder / ".cargo" / "config.toml").write_text(f'[build]\ntarget-dir = "{target}"\n')
    return folder


def native_run(folder: Path, marker_text: str):
    result = run(["cargo", "run", "--offline", "--locked", "--quiet"], folder)
    return {"exit": result["exit"], "timedOut": result["timedOut"],
            "printedSuccess": marker_text in result["stdout"], "stdoutTail": tail(result["stdout"]),
            "stderrTail": tail(result["stderr"], 4)}


def native_test(folder: Path):
    result = run(["cargo", "test", "--offline", "--locked", "--quiet"], folder, timeout=180)
    summary = [line for line in result["stdout"].splitlines() if line.startswith("test result:")]
    return {"exit": result["exit"], "timedOut": result["timedOut"], "passed": result["exit"] == 0,
            "summary": summary[-1] if summary else tail(result["stderr"], 3)}


def wasm_run(folder: Path, target: Path, binary: str, marker_text: str):
    build = run(["cargo", "build", "--offline", "--locked", "--quiet", "--target", "wasm32-wasip1"], folder, timeout=180)
    if build["exit"] != 0:
        return {"built": False, "stderrTail": tail(build["stderr"])}
    command, _ = wasi_command(target / "wasm32-wasip1" / "debug" / f"{binary}.wasm")
    result = run(command, folder)
    return {"built": True, "exit": result["exit"], "timedOut": result["timedOut"],
            "printedSuccess": marker_text in result["stdout"], "stdoutTail": tail(result["stdout"])}


def rustfmt_clean(source: str, scratch: Path) -> bool:
    path = scratch / f"fmt_check_{threading.get_ident()}.rs"
    path.write_text(source)
    return subprocess.run(["rustfmt", "--edition", "2024", "--check", str(path)],
                          capture_output=True).returncode == 0


def check_line(stderr: str):
    found = stderr.find("crabrix check:")
    return stderr[found:].splitlines()[0] if found >= 0 else None


def harness_attempt(lid: str, learner: str, harness: str, root: Path, target: Path, wasm: bool,
                    lock: bytes) -> dict:
    """One graded Run as the app performs it, with a fresh nonce."""
    nonce = secrets.token_hex(16)
    instrumented = instrument(learner, harness, verdict(lid), nonce)
    if instrumented is None:
        return {"instrumented": False, "compiled": False, "passed": False}
    wired, check = instrumented
    folder = project_copy(lid, wired, root, target, check)
    command = ["cargo", "build", "--offline", "--locked", "--quiet"]
    if wasm:
        command += ["--target", "wasm32-wasip1"]
    build = run(command, folder, timeout=300)
    record = {"instrumented": True, "compiled": build["exit"] == 0,
              "lockUnchanged": (folder / "Cargo.lock").read_bytes() == lock}
    if not record["compiled"]:
        return {**record, "passed": False, "stderrTail": tail(build["stderr"], 6)}
    if wasm:
        command, _ = wasi_command(target / "wasm32-wasip1" / "debug" / f"{lid}.wasm")
    else:
        command = [str(target / "debug" / lid)]
    result = run(command, folder)
    stdout = result["stdout"]
    return {**record, "exit": result["exit"], "timedOut": result["timedOut"],
            "passed": attempt_passed(result["exit"], stdout, verdict(lid), nonce),
            "verdictLines": sum(line.startswith(verdict(lid)) for line in stdout.splitlines()),
            "markerPrinted": marker(lid) in stdout,
            "check": check_line(result["stderr"]),
            "stdoutTail": tail(stdout.replace(nonce, "<nonce>"), 2)}


def variant_ok(category: str, outcome: dict) -> bool:
    if not (outcome["compiled"] and outcome["lockUnchanged"]):
        return False
    if category in ("reference", "referenceWithoutMarker"):
        return (outcome["passed"] and outcome["verdictLines"] == 1 and outcome["check"] is None
                and outcome["markerPrinted"] == (category == "reference"))
    if outcome["passed"]:
        return False
    if category in ("markerForgery", "macroShadowing"):
        return outcome["markerPrinted"]
    if category == "earlyExit":
        return outcome["exit"] == 0 and outcome["verdictLines"] == 1
    return True


def verify_harness(lid: str, starter: str, solution: str, root: Path, target: Path) -> dict:
    source = (HARNESS / f"{lid}.rs").read_text()
    shipped = json.loads((COURSE / "checks" / f"{lid}.json").read_text())["evidence"].get("harness")
    lock = (COURSE / "projects" / lid / "Cargo.lock").read_bytes()
    record = {"verdict": verdict(lid), "sourceSHA256": hashlib.sha256(source.encode()).hexdigest(),
              "isShipped": shipped == {"source": source, "verdict": verdict(lid)},
              "rustfmtClean": rustfmt_clean(source, root),
              "verdictStatementOnce": source.count(f'println!("{verdict(lid)}");') == 1,
              "variants": []}
    for category, name, learner, _ in variants(lid, starter, solution):
        entry = {"category": category, "name": name,
                 "native": harness_attempt(lid, learner, source, root, target, False, lock),
                 "wasm": harness_attempt(lid, learner, source, root, target, True, lock)}
        entry["ok"] = variant_ok(category, entry["native"]) and variant_ok(category, entry["wasm"])
        record["variants"].append(entry)
    record["passed"] = bool(record["isShipped"] and record["rustfmtClean"] and record["verdictStatementOnce"]
                            and all(v["ok"] for v in record["variants"]))
    return record


def verify_lab(lid: str, root: Path, target: Path) -> dict:
    marker_text = marker(lid)
    starter = (HERE / "starters" / f"{lid}.rs").read_text()
    solution = (HERE / "solutions" / f"{lid}.rs").read_text()
    harness = (HARNESS / f"{lid}.rs").read_text()
    shipped = (COURSE / "projects" / lid / "src" / "main.rs").read_text()
    lock = (COURSE / "projects" / lid / "Cargo.lock").read_bytes()
    manifest = (COURSE / "projects" / lid / "Cargo.toml").read_text()
    record = {"id": lid, "marker": marker_text,
              "contractSHA256": hashlib.sha256(json.dumps(
                  {"starter": starter, "solution": solution, "mutants": MUTANTS[lid], "harness": harness},
                  sort_keys=True).encode()).hexdigest(),
              "starterIsShipped": starter == shipped,
              "manifestProfile": 'tokio={version="=1.54.1",default-features=false,features=["rt","sync"]}' in manifest,
              "rustfmtClean": {"starter": rustfmt_clean(starter, root), "solution": rustfmt_clean(solution, root)}}
    folder = project_copy(lid, solution, root, target)
    record["solution"] = {"native": native_run(folder, marker_text), "test": native_test(folder),
                          "wasm": wasm_run(folder, target, lid, marker_text)}
    record["solution"]["lockUnchanged"] = (folder / "Cargo.lock").read_bytes() == lock
    folder = project_copy(lid, starter, root, target)
    record["starter"] = {"native": native_run(folder, marker_text), "test": native_test(folder),
                         "wasm": wasm_run(folder, target, lid, marker_text)}
    record["starter"]["lockUnchanged"] = (folder / "Cargo.lock").read_bytes() == lock
    record["mutants"] = []
    for name, old, new in MUTANTS[lid]:
        assert solution.count(old) == 1, (lid, name)
        folder = project_copy(lid, solution.replace(old, new), root, target)
        outcome = native_run(folder, marker_text)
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
    record["harness"] = verify_harness(lid, starter, solution, root, target)
    record["passed"] = bool(solution_ok and starter_rejected and mutants_rejected and record["starterIsShipped"]
                            and record["manifestProfile"] and all(record["rustfmtClean"].values())
                            and record["solution"]["lockUnchanged"] and record["starter"]["lockUnchanged"]
                            and record["harness"]["passed"])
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


def harness_summary(records: list) -> dict:
    summary = {}
    for record in records:
        for entry in record["harness"]["variants"]:
            row = summary.setdefault(entry["category"], {"variants": 0, "runs": 0, "ok": 0})
            row["variants"] += 1
            row["runs"] += 2
            row["ok"] += entry["ok"]
    return summary


def main() -> None:
    parser = argparse.ArgumentParser(description="Verify the Tokio labs, harnesses and examples.")
    parser.add_argument("--only", nargs="+", metavar="ID", help="check only these labs; print, do not write")
    parser.add_argument("--jobs", type=int, default=4, help="labs verified at once (default 4)")
    args = parser.parse_args()
    labs = [lid for lid in MUTANTS]
    assert sorted(labs) == sorted(p.name for p in (COURSE / "projects").iterdir() if p.is_dir())
    if args.only:
        assert set(args.only) <= set(labs), set(args.only) - set(labs)
        labs = [lid for lid in labs if lid in args.only]
    else:
        assert sorted(labs) == sorted(p.stem for p in HARNESS.glob("*.rs"))
    with tempfile.TemporaryDirectory(prefix="crabrix-tokio-verify-") as temporary:
        root = Path(temporary)
        targets = queue.Queue()
        for index in range(max(1, args.jobs)):
            targets.put(root / f"target-{index}")

        def one(lid):
            target = targets.get()
            try:
                record = verify_lab(lid, root, target)
            finally:
                targets.put(target)
            print(f"{lid}: {'passed' if record['passed'] else 'FAILED'}", flush=True)
            return record

        with ThreadPoolExecutor(max_workers=max(1, args.jobs)) as pool:
            records = list(pool.map(one, labs))
        if args.only:
            for record in records:
                for entry in record["harness"]["variants"]:
                    if not entry["ok"]:
                        print(json.dumps(entry, indent=1))
            print(json.dumps(harness_summary(records), indent=1))
            sys.exit(0 if all(r["passed"] for r in records) else 1)
        examples = verify_examples(root, root / "target-0")
        for record in examples:
            print(f"example {record['id']}: {'passed' if record['passed'] else 'FAILED'}", flush=True)
    summary = harness_summary(records)
    report = {
        "toolchain": {"rustc": version(["rustc", "--version"]), "cargo": version(["cargo", "--version"]),
                      "rustfmt": version(["rustfmt", "--version"]),
                      "wasiRuntime": wasi_command(Path("x.wasm"))[1],
                      "host": f"{platform.system()} {platform.machine()}"},
        "profile": 'tokio = { version = "=1.54.1", default-features = false, features = ["rt", "sync"] }',
        "harnessContract": "cargo-harness-v1 (crabrix-poc docs/lesson-cargo-harness.md)",
        "harnessSummary": {"labs": len(records),
                           "harnessedLabs": sum(r["harness"]["passed"] for r in records),
                           "byCategory": summary,
                           "allPassed": all(r["harness"]["passed"] for r in records)},
        "labs": records, "examples": examples,
        "allPassed": all(r["passed"] for r in records) and all(r["passed"] for r in examples),
    }
    (HERE / "verification.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n")
    for category, row in summary.items():
        print(f"{category}: {row['ok']}/{row['variants']} variants ({row['runs']} runs)")
    print("all passed" if report["allPassed"] else "FAILURES: see verification.json")
    sys.exit(0 if report["allPassed"] else 1)


if __name__ == "__main__":
    main()
