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
"""
import hashlib
import json
import os
import re
import shutil
import signal
import subprocess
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
    print("cargo lab", lid, "ok")
    return record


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


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "wasi-run.mjs").write_text(WASI_RUNNER)
    contracts = json.loads((HERE / "lab-contracts.json").read_text())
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
    wrong = sum(1 for lab in report["cargoLabs"] if not lab["cases"]["wrong"]["passed"])
    report["summary"] = {
        "cargoLabs": len(report["cargoLabs"]), "stdLabs": len(report["stdLabs"]),
        "wrongVariantsRejected": wrong + sum(1 for lab in report["stdLabs"]
                                             for case in lab["cases"] if case["kind"] == "wrong" and not case["passed"]),
        "forgedVariantsRejected": sum(1 for lab in report["cargoLabs"] if not lab["cases"]["forgedVerdict"]["passed"]),
        "allPassed": True,
    }
    (HERE / "verification.json").write_text(json.dumps(report, indent=2) + "\n")
    print("Verified", len(report["cargoLabs"]), "Cargo labs,", len(report["stdLabs"]),
          "std-v1 lab, the desktop example, the reading lesson and the prose probes")


if __name__ == "__main__":
    main()
