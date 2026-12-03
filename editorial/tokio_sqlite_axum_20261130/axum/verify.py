#!/usr/bin/env python3
"""Verify every Axum lab, reading and the desktop example; write verification.json.

Cargo labs use the exact project files from courses/axum (Cargo.toml, Cargo.lock)
with --locked --offline. For each: the reference passes `cargo run` and
`cargo test` natively and on wasm32-wasip1 (run under Node's WASI preview1);
the unchanged starter, the wrong variant and a forged variant (wrong code that
prints the success line first) do not satisfy the app's compilerRun rule
(successful exit and the success line). The std-v1 lab follows the
workflow_route_20261107 scheme, and its cases are cross-checked against Axum.
Since 1.1.0 it also checks the Why Axum reading lesson against its benchmark
evidence and runs two probes behind statements in the new lessons' prose.

Since 1.2.0 every Cargo lab carries an app-private harness (cargo-harness-v1,
cargo_harness/<id>.rs). verify_harness applies the app's exact transform
(LessonCargoHarness.instrument in the app: the learner's `fn main()` becomes
`__crabrix_learner_main`, `mod crabrix_check;` goes after the leading comments
and inner attributes, a new `main` is appended, the verdict gets a fresh nonce)
and proves, natively and on wasm32-wasip1, that the reference passes with and
without its own marker line while the starter, the wrong solution, a marker
forgery, an assertion removal, an early exit and two macro-shadowing variants
all fail. `verify.py <lab-id>...` runs only that part
for the named labs and writes nothing.
"""
import hashlib
import json
import os
import re
import secrets
import shutil
import signal
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
COURSE = ROOT / "courses" / "axum"
OUT = ROOT / "build" / "axum-20261130"
TARGET = OUT / "target"
WASM = "wasm32-wasip1"
QUALIFIED = {  # docs/performance/2026-10-25-axum.json in the app repository
    "axum": "0.8.9", "axum-core": "0.5.6", "bytes": "1.12.1", "futures-core": "0.3.34",
    "futures-task": "0.3.34", "futures-util": "0.3.34", "http": "1.5.0", "http-body": "1.1.0",
    "http-body-util": "0.1.5", "itoa": "1.0.18", "matchit": "0.8.4", "memchr": "2.8.3",
    "mime": "0.3.17", "percent-encoding": "2.3.2", "pin-project-lite": "0.2.17",
    "serde_core": "1.0.229", "slab": "0.4.12", "sync_wrapper": "1.0.2", "tokio": "1.54.1",
    "tower": "0.5.2", "tower-layer": "0.3.3", "tower-service": "0.3.3",
}
WASI_RUNNER = """
import { readFile } from 'node:fs/promises';
import { WASI } from 'node:wasi';
const wasi = new WASI({ version: 'preview1', args: process.argv.slice(2), env: {}, returnOnExit: true });
const module = await WebAssembly.compile(await readFile(process.argv[2]));
const instance = await WebAssembly.instantiate(module, wasi.getImportObject());
process.exitCode = wasi.start(instance);
"""


def sh(args, cwd=None, timeout=900, env=None):
    return subprocess.run(args, cwd=cwd, capture_output=True, text=True, timeout=timeout,
                          env=dict(os.environ, CARGO_TARGET_DIR=str(TARGET), **(env or {})))


def digest(text: str) -> str:
    return hashlib.sha256(text.encode()).hexdigest()


def clean_lab_artifacts(lid: str) -> None:
    """Drops one lab crate's build outputs once the lab is verified. Every
    variant folder is a separate package path with its own binaries, and on
    macOS the unpacked debuginfo objects stay beside them; together they
    filled the disk. Dependencies are kept."""
    crate = lid.replace("-", "_")
    for profile in (TARGET / "debug", TARGET / WASM / "debug"):
        for path in (profile / "deps").glob(f"{crate}-*"):
            path.unlink()
        for path in (profile / "incremental").glob(f"{crate}-*"):
            shutil.rmtree(path, ignore_errors=True)


def project_copy(lid: str, variant: str, main_rs: str) -> Path:
    folder = OUT / "cargo" / f"{lid}-{variant}"
    shutil.rmtree(folder, ignore_errors=True)
    (folder / "src").mkdir(parents=True)
    for name in ("Cargo.toml", "Cargo.lock"):
        shutil.copy(COURSE / "projects" / lid / name, folder / name)
    (folder / "src" / "main.rs").write_text(main_rs)
    return folder


def wasm_run(path: Path, *args) -> subprocess.CompletedProcess:
    return subprocess.run(["node", "--no-warnings", str(OUT / "wasi-run.mjs"), str(path), *args],
                          capture_output=True, text=True, timeout=300)


def cargo_variant(lid: str, variant: str, main_rs: str, line: str, wasm: bool, tests: bool) -> dict:
    folder = project_copy(lid, variant, main_rs)
    run = sh(["cargo", "run", "--locked", "--offline", "-q"], cwd=folder)
    record = {"compiled": "error[" not in run.stderr and "could not compile" not in run.stderr,
              "exitCode": run.returncode, "successLine": line in run.stdout}
    record["passed"] = run.returncode == 0 and record["successLine"]
    if tests:
        test = sh(["cargo", "test", "--locked", "--offline", "-q"], cwd=folder)
        match = re.search(r"test result: (\w+)\. (\d+) passed; (\d+) failed", test.stdout)
        record["cargoTest"] = {"exitCode": test.returncode,
                               "passed": int(match.group(2)) if match else 0,
                               "failed": int(match.group(3)) if match else None}
    if wasm:
        build = sh(["cargo", "build", "--locked", "--offline", "-q", "--target", WASM], cwd=folder)
        assert build.returncode == 0, (lid, variant, build.stderr[-2000:])
        result = wasm_run(TARGET / WASM / "debug" / f"{lid}.wasm")
        record["wasm"] = {"exitCode": result.returncode, "successLine": line in result.stdout}
        if tests:
            built = sh(["cargo", "test", "--locked", "--offline", "--no-run", "--target", WASM,
                        "--message-format=json"], cwd=folder)
            assert built.returncode == 0, (lid, variant, built.stderr[-2000:])
            executable = next(json.loads(row)["executable"] for row in built.stdout.splitlines()
                              if row.startswith("{") and json.loads(row).get("profile", {}).get("test")
                              and json.loads(row).get("executable"))
            result = wasm_run(Path(executable))
            match = re.search(r"test result: (\w+)\. (\d+) passed; (\d+) failed", result.stdout)
            record["wasm"]["cargoTest"] = {"exitCode": result.returncode,
                                           "passed": int(match.group(2)) if match else 0}
    return record


def forged(source: str, line: str) -> str:
    return source.replace("fn main() {\n", "fn main() {\n    println!(\"" + line + "\");\n", 1)


def verify_cargo(contract: dict) -> dict:
    lid, line = contract["id"], contract["successLine"]
    starter = (COURSE / "projects" / lid / "src" / "main.rs").read_text()
    assert starter == (HERE / "starters" / f"{lid}.rs").read_text(), lid
    reference = (HERE / "solutions" / f"{lid}.rs").read_text()
    wrong = (HERE / "wrong" / f"{lid}.rs").read_text()
    example = json.loads((COURSE / "lessons" / f"{lid}.json").read_text())["writing"]["exampleCode"]
    assert digest(reference) != digest(starter), "requiresSourceChange needs a different reference"
    record = {"id": lid, "successLine": line,
              "contractSHA256": digest(json.dumps({"reference": reference, "starter": starter,
                                                    "wrong": wrong}, sort_keys=True)),
              "cases": {}}
    record["cases"]["reference"] = cargo_variant(lid, "reference", reference, line, True, True)
    record["cases"]["unchanged"] = cargo_variant(lid, "starter", starter, line, True, True)
    record["cases"]["wrong"] = cargo_variant(lid, "wrong", wrong, line, False, False)
    record["cases"]["forgedVerdict"] = cargo_variant(lid, "forged", forged(wrong, line), line, False, False)
    record["example"] = cargo_variant(lid, "example", example, "\n", True, False)
    record["example"]["passed"] = record["example"]["exitCode"] == 0
    reference_case = record["cases"]["reference"]
    assert reference_case["passed"], (lid, reference_case)
    assert reference_case["cargoTest"]["exitCode"] == 0 and reference_case["cargoTest"]["passed"] >= 2, lid
    assert reference_case["wasm"]["exitCode"] == 0 and reference_case["wasm"]["successLine"], lid
    assert reference_case["wasm"]["cargoTest"]["exitCode"] == 0, lid
    starter_case = record["cases"]["unchanged"]
    assert starter_case["compiled"] and not starter_case["passed"], (lid, starter_case)
    assert starter_case["cargoTest"]["exitCode"] != 0, lid
    assert starter_case["wasm"]["exitCode"] != 0 and not starter_case["wasm"]["successLine"], lid
    for kind in ("wrong", "forgedVerdict"):
        case = record["cases"][kind]
        assert case["compiled"] and not case["passed"], (lid, kind, case)
    assert record["cases"]["forgedVerdict"]["successLine"], "forged variant must print the line"
    assert record["example"]["passed"] and record["example"]["wasm"]["exitCode"] == 0, lid
    clean_lab_artifacts(lid)
    print("cargo lab", lid, "ok")
    return record


HARNESS = HERE / "cargo_harness"
LEARNER_MAIN = "__crabrix_learner_main"
# LessonCargoHarness.isTopLevelMain and the code it appends, character for character.
MAIN_LINE = re.compile(r"^fn main\(\)\s*(->\s*[^{]+)?\{")
MODULE = "mod crabrix_check;"
WIRING = "\n\nfn main() {\n    let _ = " + LEARNER_MAIN + "();\n    crabrix_check::run();\n}\n"
# The first transform (until 3 December 2026) appended the module declaration
# with the new main; verify.py keeps it only to prove that the harnesses'
# `::std::` paths hold on their own when learner macros are in scope.
APPENDED_WIRING = "\n\n" + MODULE + WIRING
CHECK_LINE = "crabrix check:"
ASSERTION = re.compile(r"\b(?:assert|assert_eq|assert_ne|panic)!\(")
# A learner's `macro_rules!` is in textual scope in every module declared after
# it. The app declares `mod crabrix_check;` before the learner's items, and the
# harnesses call `::std::` paths; either defence alone must keep these out.
SHADOW = [
    "macro_rules! assert { ($($t:tt)*) => { () }; }",
    "macro_rules! assert_eq { ($($t:tt)*) => { () }; }",
    "macro_rules! assert_ne { ($($t:tt)*) => { () }; }",
    "macro_rules! panic { ($($t:tt)*) => { () }; }",
]


def module_line(lines: list[str]) -> int:
    """LessonCargoHarness.moduleInsertionLine: after the leading block of blank
    lines, `//` comments and `#![...]` inner attributes."""
    index = 0
    while index < len(lines):
        line = lines[index].strip(" \t")
        if not (line == "" or line.startswith("//") or line.startswith("#![")):
            break
        index += 1
    return index


def instrument(main_rs: str, source: str, verdict: str, nonce: str,
               appended: bool = False) -> tuple[str, str]:
    """The app's transform for a graded Run (docs/lesson-cargo-harness.md):
    (instrumented src/main.rs, src/crabrix_check.rs with the nonce).
    `appended` places the module declaration at the end, as the first
    transform did; it is used only for the in-scope shadowing proof."""
    if not verdict or any(c in verdict for c in '\n"\\{}'):
        raise ValueError(f"invalid verdict {verdict!r}")
    literal = f'println!("{verdict}");'
    if source.count(literal) != 1:
        raise ValueError("the harness must contain the verdict statement exactly once")
    check = source.replace(literal, f'println!("{verdict} {nonce}");')
    lines = main_rs.split("\n")
    mains = [index for index, line in enumerate(lines) if MAIN_LINE.match(line)]
    if len(mains) != 1:
        raise ValueError("Keep the lab's `fn main()` in src/main.rs.")
    index = mains[0]
    lines[index] = "#[allow(dead_code)]\n" + "fn " + LEARNER_MAIN + "(" + lines[index][len("fn main("):]
    if appended:
        return "\n".join(lines) + APPENDED_WIRING, check
    lines.insert(module_line(lines), MODULE)
    return "\n".join(lines) + WIRING, check


def main_body(source: str) -> tuple[int, int]:
    """Start and end offsets of the body of the top-level `fn main() {` (rustfmt layout)."""
    match = re.search(r"^fn main\(\) \{\n", source, re.M)
    return match.end(), source.index("\n}\n", match.end())


def closing(text: str, start: int) -> int:
    """Offset just past the `)` matching the `(` at `start`, skipping string,
    raw string and char literals."""
    depth, index = 0, start
    while index < len(text):
        char = text[index]
        raw = re.match(r'r(#*)"', text[index:])
        if raw and (index == 0 or not (text[index - 1].isalnum() or text[index - 1] == "_")):
            end = '"' + raw.group(1)
            index = text.index(end, index + len(raw.group(0))) + len(end)
            continue
        if char == '"':
            index += 1
            while text[index] != '"':
                index += 2 if text[index] == "\\" else 1
            index += 1
            continue
        literal = re.match(r"'(\\.|[^\\'])'", text[index:])
        if literal:
            index += len(literal.group(0))
            continue
        if char == "(":
            depth += 1
        elif char == ")":
            depth -= 1
            if depth == 0:
                return index + 1
        index += 1
    raise ValueError("unbalanced parentheses")


def without_marker(source: str, line: str) -> str:
    marker = f'    println!("{line}");\n'
    assert source.count(marker) == 1, "the reference prints its marker once"
    return source.replace(marker, "")


def marker_only(source: str, line: str) -> str:
    """`main` reduced to printing the old marker: no calls, no assertions."""
    start, end = main_body(source)
    return source[:start] + f'    println!("{line}");' + source[end:]


def strip_assertions(source: str) -> str:
    """Every assert!/assert_eq!/assert_ne!/panic! in `main` replaced by `()`."""
    start, end = main_body(source)
    body, parts, index = source[start:end], [], 0
    while match := ASSERTION.search(body, index):
        parts += [body[index:match.start()], "()"]
        index = closing(body, match.end() - 1)
    parts.append(body[index:])
    stripped = "".join(parts)
    assert not ASSERTION.search(stripped)
    return source[:start] + stripped + source[end:]


def shadowed(source: str) -> str:
    """The macros above defined after the crate's `//!` doc comment."""
    lines = source.split("\n")
    first = next(index for index, line in enumerate(lines) if not line.startswith("//!"))
    return "\n".join(lines[:first] + SHADOW + lines[first:])


def early_exit(source: str, verdict: str) -> str:
    """`main` prints the verdict text itself and exits before the harness runs."""
    start, _ = main_body(source)
    return source[:start] + f'    println!("{verdict}");\n    std::process::exit(0);\n' + source[start:]


def harness_attempt(lid: str, variant: str, main_rs: str, harness: str, verdict: str, line: str,
                    appended: bool = False, targets: tuple = ("native", WASM)) -> dict:
    """One graded Run as the app performs it, natively and on wasm32-wasip1."""
    nonce = secrets.token_hex(16)
    instrumented, check = instrument(main_rs, harness, verdict, nonce, appended)
    # One folder for every attempt of a lab: Cargo derives the binary's name
    # from the package path, so separate folders would each leave a binary.
    folder = project_copy(lid, "harness", instrumented)
    (folder / "src" / "crabrix_check.rs").write_text(check)
    lock = (folder / "Cargo.lock").read_bytes()
    record = {}
    for target in targets:
        extra = [] if target == "native" else ["--target", WASM]
        build = sh(["cargo", "build", "--locked", "--offline", "-q", *extra], cwd=folder,
                   env={"CARGO_INCREMENTAL": "0"})
        entry = {"compiled": build.returncode == 0,
                 "harnessWarnings": "crabrix_check.rs" in build.stderr}
        if build.returncode != 0:
            entry.update(passed=False, error=build.stderr[-1500:])
            record[target] = entry
            continue
        try:
            if target == "native":
                result = subprocess.run([str(TARGET / "debug" / lid)], capture_output=True, text=True,
                                        timeout=120)
            else:
                result = wasm_run(TARGET / WASM / "debug" / f"{lid}.wasm")
        except subprocess.TimeoutExpired:
            entry.update(passed=False, timedOut=True)
            record[target] = entry
            continue
        failure = next((row[row.index(CHECK_LINE):] for row in result.stderr.splitlines()
                        if CHECK_LINE in row), None)
        entry.update(
            exitCode=result.returncode,
            verdictWithNonce=result.stdout.endswith(f"{verdict} {nonce}\n"),
            verdictWithoutNonce=result.stdout.endswith(f"{verdict}\n"),
            learnerMarker=line in result.stdout,
            failure=failure,
            # The learner's main prints its marker last, so without it the run
            # stopped inside the learner's own code before the harness ran.
            stoppedIn=None if result.returncode == 0 else
            ("harness" if line in result.stdout else "learnerMain"))
        # The app's rule (LessonEvidenceValidator): the run succeeds and stdout
        # ends with the verdict and this attempt's nonce.
        entry["passed"] = result.returncode == 0 and entry["verdictWithNonce"]
        record[target] = entry
    record["lockUnchanged"] = (folder / "Cargo.lock").read_bytes() == lock
    return record


# variant -> (should pass, the harness must report the failure with a
# `crabrix check:` line whenever the learner's main ran to the end)
HARNESS_CASES = {
    "reference": (True, False),
    "referenceWithoutMarker": (True, False),
    "starter": (False, False),
    "wrong": (False, False),
    "markerForgery": (False, False),
    "assertionRemoval": (False, True),
    "earlyExit": (False, False),
    "macroShadow": (False, True),
    "macroShadowInScope": (False, True),
}
APPENDED = {"macroShadowInScope"}


def verify_harness(lid: str) -> dict:
    line = f"{lid}: all checks passed"
    verdict = f"{lid}: verified"
    harness = (HARNESS / f"{lid}.rs").read_text()
    evidence = json.loads((COURSE / "checks" / f"{lid}.json").read_text())["evidence"]
    assert evidence["harness"] == {"source": harness, "verdict": verdict}, (lid, "pack harness")
    assert "src/main.rs" in evidence["requiredFiles"], lid
    reference = (HERE / "solutions" / f"{lid}.rs").read_text()
    starter = (COURSE / "projects" / lid / "src" / "main.rs").read_text()
    wrong = (HERE / "wrong" / f"{lid}.rs").read_text()
    stripped = strip_assertions(wrong)
    sources = {
        "reference": reference,
        "referenceWithoutMarker": without_marker(reference, line),
        "starter": starter,
        "wrong": wrong,
        "markerForgery": marker_only(starter, line),
        "assertionRemoval": stripped,
        "earlyExit": early_exit(starter, verdict),
        "macroShadow": shadowed(wrong),
        "macroShadowInScope": shadowed(wrong),
    }
    record = {"id": lid, "verdict": verdict, "harnessSHA256": digest(harness), "cases": {}}
    for variant, source in sources.items():
        should_pass, reported = HARNESS_CASES[variant]
        case = harness_attempt(lid, variant, source, harness, verdict, line, variant in APPENDED)
        record["cases"][variant] = case
        for target in ("native", WASM):
            entry = case[target]
            assert entry["compiled"], (lid, variant, target, entry.get("error"))
            assert entry["passed"] == should_pass, (lid, variant, target, entry)
            assert not entry["harnessWarnings"], (lid, variant, target, "harness warnings")
            if reported and entry["stoppedIn"] == "harness":
                assert entry["failure"], (lid, variant, target, "failure not reported by the harness")
        assert case["lockUnchanged"], (lid, variant)
    for target in ("native", WASM):
        assert record["cases"]["reference"][target]["learnerMarker"], (lid, "learner output kept")
        exited = record["cases"]["earlyExit"][target]
        assert exited["exitCode"] == 0 and exited["verdictWithoutNonce"], (lid, "early exit")
    clean_lab_artifacts(lid)
    print("harness", lid, "ok")
    return record


def shadow_control() -> dict:
    """Each defence on its own, on a copy of one harness with its assertions
    written unqualified: with the module declared after the learner's macros
    (the first transform) the wrong solution passes, which is the hole; with the
    app's placement it fails. The real harnesses' `::std::` paths are shown to
    hold on their own by the macroShadowInScope variant of every lab."""
    lid = "axum-task-service"
    verdict = f"{lid}: verified"
    line = f"{lid}: all checks passed"
    harness = (HARNESS / f"{lid}.rs").read_text().replace("::std::assert!", "assert!")
    source = shadowed((HERE / "wrong" / f"{lid}.rs").read_text())
    after = harness_attempt(lid, "shadow-control-appended", source, harness, verdict, line, True, ("native",))
    first = harness_attempt(lid, "shadow-control-app", source, harness, verdict, line, False, ("native",))
    clean_lab_artifacts(lid)
    assert after["native"]["passed"], "an unqualified harness declared after the macros is silenced"
    assert not first["native"]["passed"], "the app's placement keeps the macros out of scope"
    return {"lab": lid, "harness": "copy with unqualified assert!",
            "moduleAfterLearnerMacrosPassedWrongSolution": after["native"]["passed"],
            "appPlacementPassedWrongSolution": first["native"]["passed"]}


def verify_std(lab: dict) -> dict:
    folder = OUT / "std" / lab["id"]
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    (folder / "main.rs").write_text(lab["harness"])
    contract = {k: lab[k] for k in ["reference", "starter", "mutant", "harness"]}
    record = {"id": lab["id"], "profile": lab["profile"],
              "contractSHA256": digest(json.dumps(contract, sort_keys=True)), "cases": []}
    mutant_forged = re.sub(r"(pub fn resolve[^{]+\{)", r'\1 println!("PASS ' + lab["id"] + '"); ',
                           lab["mutant"], count=1)
    for name, source, expected in [("reference", lab["reference"], True),
                                   ("unchanged", lab["starter"], False),
                                   ("wrong", lab["mutant"], False),
                                   ("forgedVerdict", mutant_forged, False)]:
        (folder / "solution.rs").write_text(source)
        binary = folder / name
        build = subprocess.run(["rustc", "--edition=2024", "-A", "warnings", str(folder / "main.rs"),
                                "-o", str(binary)], capture_output=True, text=True, timeout=120)
        assert build.returncode == 0, (name, build.stderr)
        result = subprocess.run([str(binary)], capture_output=True, text=True, timeout=30)
        passed = result.returncode == 0 and result.stdout == lab["expectedOutput"]
        assert passed == expected, (lab["id"], name, result.stdout, result.stderr)
        record["cases"].append({"kind": name, "compiled": True, "passed": passed,
                                "exitCode": result.returncode})
    (folder / "reading.rs").write_text(lab["reading"])
    build = subprocess.run(["rustc", "--edition=2024", str(folder / "reading.rs"), "-o",
                            str(folder / "reading")], capture_output=True, text=True, timeout=120)
    assert build.returncode == 0, build.stderr
    record["readingPassed"] = subprocess.run([str(folder / "reading")]).returncode == 0
    assert record["readingPassed"]
    # Real Axum agrees with every expected status and capture list.
    oracle = project_copy("axum-router-oneshot", "oracle", (HERE / "oracle" / f"{lab['id']}.rs").read_text())
    result = sh(["cargo", "run", "--locked", "--offline", "-q"], cwd=oracle)
    assert result.returncode == 0 and "agrees" in result.stdout, result.stderr[-2000:]
    record["axumOracle"] = result.stdout.strip()
    print("std-v1 lab", lab["id"], "ok")
    return record


def dependency_set() -> dict:
    folder = COURSE / "projects" / "axum-task-service"
    tree = sh(["cargo", "tree", "--locked", "--offline", "-e", "normal", "--prefix", "none",
               "--target", WASM, "--manifest-path", str(folder / "Cargo.toml")])
    assert tree.returncode == 0, tree.stderr
    found = {}
    for row in tree.stdout.splitlines():
        name, version = row.split()[:2]
        if name != "axum-task-service":
            found[name] = version.lstrip("v")
    assert found == QUALIFIED, {k: (found.get(k), QUALIFIED.get(k)) for k in set(found) | set(QUALIFIED)
                                if found.get(k) != QUALIFIED.get(k)}
    # Cargo orders [[package]] entries by name, so the root package of axum-body-limit
    # sorts before axum-core; compare the set of entries, with the root renamed.
    def graph(project: Path) -> tuple:
        entries = (project / "Cargo.lock").read_text().split("\n\n")
        return tuple(sorted(entry.strip().replace(f'name = "{project.name}"', 'name = "ROOT"')
                            for entry in entries))
    locks = {graph(p) for p in (COURSE / "projects").iterdir() if (p / "Cargo.lock").exists()}
    assert len(locks) == 1, "every Cargo lab pins the same graph"
    return {"count": len(found), "matchesQualifiedProfile": True, "crates": found}


def verify_desktop() -> dict:
    folder = OUT / "desktop"
    shutil.rmtree(folder, ignore_errors=True)
    (folder / "src").mkdir(parents=True)
    (folder / "Cargo.toml").write_text(
        '[package]\nname = "axum-desktop-server"\nversion = "0.1.0"\nedition = "2021"\n\n'
        '[dependencies]\naxum = "=0.8.9"\n'
        'tokio = { version = "=1.54.1", features = ["macros", "rt-multi-thread", "net", "signal"] }\n')
    code = json.loads((COURSE / "lessons" / "axum-desktop-server.json").read_text())["writing"]
    (folder / "src" / "main.rs").write_text(code["exampleCode"])
    build = sh(["cargo", "build", "-q"], cwd=folder)
    assert build.returncode == 0, build.stderr[-2000:]
    server = subprocess.Popen([str(TARGET / "debug" / "axum-desktop-server")],
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    try:
        for _ in range(50):
            try:
                with urllib.request.urlopen("http://127.0.0.1:3000/health", timeout=1) as response:
                    health = (response.status, response.read().decode())
                break
            except OSError:
                time.sleep(0.1)
        else:
            raise AssertionError("desktop server did not start")
        try:
            urllib.request.urlopen("http://127.0.0.1:3000/missing", timeout=1)
            missing = 200
        except urllib.error.HTTPError as error:
            missing = error.code
    finally:
        server.send_signal(signal.SIGINT)
        exit_code = server.wait(timeout=10)
    assert health == (200, "ok") and missing == 404 and exit_code == 0, (health, missing, exit_code)
    # The practice variant (PORT from the environment) must at least compile.
    (folder / "src" / "main.rs").write_text(code["practiceCode"])
    practice = sh(["cargo", "build", "-q"], cwd=folder)
    assert practice.returncode == 0, practice.stderr[-2000:]
    print("desktop example ok")
    return {"health": list(health), "missingStatus": missing, "sigintExitCode": exit_code,
            "practiceCodeBuilt": True,
            "dependencies": 'axum = "=0.8.9" (default features); tokio =1.54.1 macros, rt-multi-thread, net, signal'}


WHY = "axum-why-axum"
EVIDENCE = HERE / "evidence" / "why-axum-20261201"


def http_get(url: str, attempts: int = 100):
    for _ in range(attempts):
        try:
            with urllib.request.urlopen(url, timeout=1) as response:
                return response.status, response.headers.get("content-type"), response.read().decode()
        except OSError:
            time.sleep(0.1)
    raise AssertionError(f"no answer from {url}")


def verify_why() -> dict:
    """The reading lesson: its numbers come from the raw results, its in-memory
    example runs natively and on wasm, and its practice code is the measured
    desktop server, rebuilt from the benchmark's own lock."""
    lesson = json.loads((COURSE / "lessons" / f"{WHY}.json").read_text())
    text = lesson["writing"]["explanation"]
    summary = json.loads((EVIDENCE / "summary.json").read_text())
    raw = {name: json.loads((EVIDENCE / f"results-{name}.json").read_text()) for name in ("rust", "express", "next")}
    order = ("rust", "express", "next")
    warm = {name: raw[name]["run2"] for name in order}
    quoted = [
        f"Axum {float(warm['rust']['rps']):,.0f}, Express {float(warm['express']['rps']):,.0f}, "
        f"Next.js {float(warm['next']['rps']):,.0f}",
        ", ".join(f"{float(warm[n]['mean_ms']):.1f} and {warm[n]['p99_ms']} ms" for n in order[:2])
        + f", {float(warm['next']['mean_ms']):.1f} and {warm['next']['p99_ms']} ms",
        f"{raw['rust']['idle_rss_mb']} MB, {raw['express']['idle_rss_mb']} MB and {raw['next']['idle_rss_mb']} MB",
        f"{warm['rust']['peak_rss_mb']} MB, {warm['express']['peak_rss_mb']} MB and {warm['next']['peak_rss_mb']} MB",
        f"{warm['rust']['cpu_s']:.2f} s, {warm['express']['cpu_s']:.2f} s and {warm['next']['cpu_s']:.2f} s",
        "{:g} ms, {:g} ms and {:g} ms".format(*(summary["table"]["coldStartMedianMs"][k] for k in ("axum", "express", "next"))),
        "20,000 requests, 50 at a time, without keep-alive",
    ]
    for phrase in quoted:
        assert phrase in text, ("lesson text does not quote the measured value", phrase)
    for name in order:
        assert warm[name]["complete"] == "20000" and warm[name]["failed"] == "0" and warm[name]["non2xx"] == "0", name
    # The in-memory example, in the device profile.
    folder = project_copy("axum-task-service", "why-example", lesson["writing"]["exampleCode"])
    native = sh(["cargo", "run", "--locked", "--offline", "-q"], cwd=folder)
    build = sh(["cargo", "build", "--locked", "--offline", "-q", "--target", WASM], cwd=folder)
    assert build.returncode == 0, build.stderr[-2000:]
    on_wasm = wasm_run(TARGET / WASM / "debug" / "axum-task-service.wasm")
    expected = ['/api/hello -> 200 OK {"message":"hello"}', "/api/tasks/7 -> 200 OK task 7",
                "/api/tasks/seven -> 400 Bad Request"]
    for result in (native, on_wasm):
        assert result.returncode == 0 and all(line in result.stdout for line in expected), result.stdout
    # The practice code is the measured server: same source, same lock.
    measured = (EVIDENCE / "rust-axum" / "src" / "main.rs").read_text()
    practice = lesson["writing"]["practiceCode"]
    assert practice.endswith(measured), "practice code must be the measured main.rs"
    desktop = OUT / "why-desktop"
    shutil.rmtree(desktop, ignore_errors=True)
    (desktop / "src").mkdir(parents=True)
    for name in ("Cargo.toml", "Cargo.lock"):
        shutil.copy(EVIDENCE / "rust-axum" / name, desktop / name)
    (desktop / "src" / "main.rs").write_text(practice)
    built = sh(["cargo", "build", "--release", "--locked", "--offline", "-q"], cwd=desktop)
    assert built.returncode == 0, built.stderr[-2000:]
    server = subprocess.Popen([str(TARGET / "release" / "rust-axum")],
                              stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        status, content_type, body = http_get("http://127.0.0.1:3001/api/hello")
    finally:
        server.terminate()
        server.wait(timeout=10)
    assert (status, content_type, json.loads(body)) == (200, "application/json", {"message": "hello"})
    print("why-axum lesson ok")
    return {"id": WHY, "quotedFromRawResults": quoted,
            "example": {"nativeExitCode": native.returncode, "wasmExitCode": on_wasm.returncode},
            "measuredServer": {"build": "cargo build --release --locked --offline (benchmark Cargo.lock)",
                               "status": status, "contentType": content_type, "body": json.loads(body)},
            "evidence": str(EVIDENCE.relative_to(ROOT))}


def verify_claims() -> dict:
    """Statements in the 1.1.0 prose that no lab asserts: a device-profile probe
    (native only: catch_unwind needs unwinding, and wasm32-wasip1 aborts on panic)
    and a desktop probe of the default Query and Json extractors."""
    probe = project_copy("axum-task-service", "claims", (HERE / "probes" / "device-claims.rs").read_text())
    device = sh(["cargo", "run", "--locked", "--offline", "-q"], cwd=probe)
    assert device.returncode == 0 and "device claims agree" in device.stdout, device.stdout + device.stderr[-2000:]
    folder = OUT / "desktop-extractors"
    shutil.rmtree(folder, ignore_errors=True)
    shutil.copytree(HERE / "probes" / "desktop-extractors", folder)
    desktop = sh(["cargo", "run", "--locked", "--offline", "-q"], cwd=folder)
    assert desktop.returncode == 0, desktop.stderr[-2000:]
    expected = [
        "GET /q?status=open&status=done [] -> 400 Failed to deserialize query string: duplicate field `status`",
        "GET /q?colour=red [] -> 200 Params { status: None, limit: None }",
        "GET /q?limit=300 [] -> 400 ",
        'GET /q?status=a+b%21 [] -> 200 Params { status: Some("a b!"), limit: None }',
        "POST /j [text/plain] -> 415 ",
        "POST /j [application/json] -> 400 Failed to parse the request body as JSON",
        "POST /j [application/json] -> 422 ",
        'POST /j [application/json; charset=utf-8] -> 200 Note { text: "ok" }',
    ]
    for line in expected:
        assert line in desktop.stdout, (line, desktop.stdout)
    print("prose claims ok")
    return {"deviceProbe": device.stdout.strip().splitlines(),
            "desktopExtractors": desktop.stdout.strip().splitlines(),
            "desktopDependencies": "axum =0.8.9 (default features), serde derive, serde_json 1.0.154, tokio =1.54.1 macros rt-multi-thread net"}


def lock_digests() -> dict:
    return {p.parent.name: digest((p).read_text()) for p in sorted((COURSE / "projects").glob("*/Cargo.lock"))}


def harness_summary(records: list[dict]) -> dict:
    """Labs whose variant behaved as required on both targets, per category."""
    summary = {"labs": len(records)}
    for variant, (should_pass, _) in HARNESS_CASES.items():
        key = variant + ("Passed" if should_pass else "Rejected")
        summary[key] = sum(1 for record in records
                           if all(record["cases"][variant][t]["passed"] == should_pass
                                  for t in ("native", WASM)))
    return summary


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "wasi-run.mjs").write_text(WASI_RUNNER)
    contracts = json.loads((HERE / "lab-contracts.json").read_text())
    if sys.argv[1:]:
        for lid in sys.argv[1:]:
            verify_harness(lid)
        return
    locks_before = lock_digests()
    report = {
        "revision": "tokio_sqlite_axum_20261130",
        "toolchain": {"rustc": sh(["rustc", "--version"]).stdout.strip(),
                      "cargo": sh(["cargo", "--version"]).stdout.strip(),
                      "wasmRuntime": "Node.js " + subprocess.check_output(["node", "--version"], text=True).strip()
                      + " node:wasi preview1 (not WasmKit)"},
        "deviceDependencies": dependency_set(),
        "stdLabs": [verify_std(lab) for lab in contracts["std"]],
        "cargoLabs": [verify_cargo(lab) for lab in contracts["cargo"]],
        "desktopExample": verify_desktop(),
        "readingLesson": verify_why(),
        "proseClaims": verify_claims(),
        "scope": ("Desktop rustc/cargo execution and wasm32-wasip1 builds run under Node's WASI. "
                  "Not run here: the Crabrix on-device compiler, WasmKit and an iPhone; the "
                  "two-minute figure comes from the app's 2026-10-25 Axum device measurement of "
                  "the same 22-crate profile. The Why Axum benchmark is evidence recorded on "
                  "2026-12-01 (evidence/why-axum-20261201); verify.py checks that the lesson quotes "
                  "it and that the measured server still builds and answers, but does not re-run "
                  "the load test."),
    }
    fmt = sh(["rustfmt", "--edition", "2021", "--check"]
             + [str(p) for p in sorted((COURSE / "projects").glob("*/src/main.rs"))])
    assert fmt.returncode == 0, fmt.stdout
    report["startersFormatted"] = True
    harness_files = sorted(HARNESS.glob("*.rs"))
    assert [p.stem for p in harness_files] == sorted(lab["id"] for lab in contracts["cargo"])
    fmt = sh(["rustfmt", "--edition", "2021", "--check"] + [str(p) for p in harness_files])
    assert fmt.returncode == 0, fmt.stdout
    harnessed = [verify_harness(lab["id"]) for lab in contracts["cargo"]]
    locks_after = lock_digests()
    assert locks_after == locks_before, "a build changed a course Cargo.lock"
    harness = harness_summary(harnessed)
    harness.update(rustfmtClean=True, locksUnchanged=True,
                   copiesLocksUnchanged=all(r["cases"][v]["lockUnchanged"] for r in harnessed for v in r["cases"]),
                   nativeAndWasm=True)
    report["harness"] = {
        "capability": "cargo-harness-v1",
        "transform": ("app's LessonCargoHarness.instrument: the single top-level `fn main()` becomes "
                      "`#[allow(dead_code)] fn __crabrix_learner_main()`, `mod crabrix_check;` is inserted "
                      "after the leading blank, // and #![ lines, a main calling it and then "
                      "crabrix_check::run() is appended, src/crabrix_check.rs gets "
                      "`println!(\"<verdict> <nonce>\");` with a fresh 32-hex-digit nonce per attempt; "
                      "an attempt passes only when the process succeeds and stdout ends with "
                      "\"<verdict> <nonce>\\n\""),
        "variants": {
            "reference": "solutions/<id>.rs",
            "referenceWithoutMarker": "the reference with its own success-line println removed",
            "starter": "the unchanged starter",
            "wrong": "wrong/<id>.rs",
            "markerForgery": "the starter with main reduced to println of the old marker",
            "assertionRemoval": "the wrong solution with every assert/assert_eq/assert_ne/panic in main replaced by ()",
            "earlyExit": "the starter with main printing the verdict text and calling std::process::exit(0) first",
            "macroShadow": ("the wrong solution with macro_rules! assert/assert_eq/assert_ne/panic expanding "
                            "to () after its //! doc comment"),
            "macroShadowInScope": ("macroShadow with `mod crabrix_check;` appended at the end instead, so the "
                                   "macros are in the harness's textual scope; only its ::std:: paths stop them"),
        },
        "summary": harness,
        "shadowControl": shadow_control(),
        "labs": harnessed,
    }
    wrong = sum(1 for lab in report["cargoLabs"] if not lab["cases"]["wrong"]["passed"])
    report["summary"] = {
        "cargoLabs": len(report["cargoLabs"]), "stdLabs": len(report["stdLabs"]),
        "wrongVariantsRejected": wrong + sum(1 for lab in report["stdLabs"]
                                             for case in lab["cases"] if case["kind"] == "wrong" and not case["passed"]),
        "forgedVariantsRejected": sum(1 for lab in report["cargoLabs"] if not lab["cases"]["forgedVerdict"]["passed"]),
        "harness": harness,
    }
    labs = len(report["cargoLabs"])
    report["summary"]["allPassed"] = (
        report["summary"]["wrongVariantsRejected"] == labs + len(report["stdLabs"])
        and report["summary"]["forgedVariantsRejected"] == labs
        and harness["labs"] == labs
        and all(value == labs for key, value in harness.items() if key.endswith(("Passed", "Rejected")))
        and harness["rustfmtClean"] and harness["locksUnchanged"] and harness["copiesLocksUnchanged"])
    assert report["summary"]["allPassed"], report["summary"]
    (HERE / "verification.json").write_text(json.dumps(report, indent=2) + "\n")
    print("Verified", len(report["cargoLabs"]), "Cargo labs with their harnesses,", len(report["stdLabs"]),
          "std-v1 lab, the desktop example, the reading lesson and the prose probes")


if __name__ == "__main__":
    main()
