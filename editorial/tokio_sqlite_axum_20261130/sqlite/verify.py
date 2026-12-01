#!/usr/bin/env python3
"""Desktop verification for the "SQLite for Your App" course (course id: sqlite).

For every graded lab it compiles the PRIVATE verification caller together with:
  reference (must pass), unchanged starter, every wrong/<lab>--*.rs variant, a
  forged verdict (prints PASS, then runs a wrong body) and a forged exit (prints
  PASS and exits 0 before the caller checks anything) -- all of which must fail.
The caller is instrumented exactly like the app's LessonHarnessNonce: the single
`println!("PASS <id>");` gets a private token, and only output that ENDS with the
tokenised verdict counts. SQL labs reach real SQLite through sql_runner.py,
a ctypes port of the on-device host (Apple's libsqlite3, same authorizer and
limits); each graded run starts with a fresh database file.

It also builds every caller + reference and every starter for wasm32-wasip1 and
checks the module's imports: SQL labs import exactly crabrix_sql.crabrix_sql_query
(i32, i32, i32, i32) -> i32; the std lab imports no SQL bridge. Finally every
lesson's exampleCode and practiceCode compiles and every exampleCode runs.

Usage: python3 editorial/tokio_sqlite_axum_20261130/sqlite/verify.py
Writes verification.json next to this file. Native WASM execution in WasmKit is
NOT covered; it belongs to the Crabrix application test suite.
"""
import concurrent.futures
import hashlib
import json
import os
import re
import secrets
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
COURSE = ROOT / "courses/sqlite"
OUT = ROOT / "build/sqlite-course-verification"
RUSTC = ["rustc", "--edition=2024"]
LABS = {
    "sqlite-typed-rows": "std-v1",
    "sqlite-upsert": "sqlite-v1",
    "sqlite-migrate-v2": "sqlite-v1",
    "sqlite-composite-index": "sqlite-v1",
    "sqlite-keyset-pagination": "sqlite-v1",
    "sqlite-left-join": "sqlite-v1",
    "sqlite-group-having": "sqlite-v1",
    "sqlite-recursive-cte": "sqlite-v1",
    "sqlite-window-functions": "sqlite-v1",
    "sqlite-triggers": "sqlite-v1",
    "sqlite-json": "sqlite-v1",
    "sqlite-full-text-search": "sqlite-v1",
}


def sha(text: str | bytes) -> str:
    return hashlib.sha256(text.encode() if isinstance(text, str) else text).hexdigest()


def compile_rust(main: Path, output: Path, target: str | None = None) -> subprocess.CompletedProcess:
    command = RUSTC + ([f"--target={target}"] if target else []) + [str(main), "-o", str(output)]
    return subprocess.run(command, capture_output=True, text=True, timeout=180, cwd=main.parent)


def forge(source: str, lab: str, exit_early: bool) -> str:
    injected = f'println!("PASS {lab}"); ' + ("std::process::exit(0); " if exit_early else "")
    forged, count = re.subn(r"(pub fn [^{]+\{)", lambda m: m.group(1) + " " + injected, source, count=1)
    assert count == 1, lab
    return forged


def instrument(harness: str, lab: str, nonce: str) -> str:
    literal = f'println!("PASS {lab}");'
    assert harness.count(literal) == 1, f"{lab}: the verdict literal must occur exactly once"
    return harness.replace(literal, f'println!("PASS {lab} {nonce}");')


def wasm_imports(path: Path) -> list[tuple[str, str, str]]:
    """Parse the import section of a wasm module: (module, name, signature)."""
    data = path.read_bytes()
    assert data[:8] == b"\0asm\x01\0\0\0", path

    def leb(position: int) -> tuple[int, int]:
        result = shift = 0
        while True:
            byte = data[position]
            position += 1
            result |= (byte & 0x7F) << shift
            shift += 7
            if byte < 0x80:
                return result, position

    def name(position: int) -> tuple[str, int]:
        length, position = leb(position)
        return data[position:position + length].decode(), position + length

    kinds = {0x7F: "i32", 0x7E: "i64", 0x7D: "f32", 0x7C: "f64"}
    types, imports, position = [], [], 8
    while position < len(data):
        section, position = data[position], position + 1
        size, position = leb(position)
        end = position + size
        if section == 1:
            count, cursor = leb(position)
            for _ in range(count):
                assert data[cursor] == 0x60
                params, cursor = leb(cursor + 1)
                ps = [kinds.get(data[cursor + i], "?") for i in range(params)]
                cursor += params
                results, cursor = leb(cursor)
                rs = [kinds.get(data[cursor + i], "?") for i in range(results)]
                cursor += results
                types.append(f"({', '.join(ps)}) -> ({', '.join(rs)})")
        elif section == 2:
            count, cursor = leb(position)
            for _ in range(count):
                module, cursor = name(cursor)
                field, cursor = name(cursor)
                kind = data[cursor]
                cursor += 1
                if kind == 0:
                    index, cursor = leb(cursor)
                    imports.append((module, field, types[index]))
                else:
                    raise AssertionError(f"unexpected import kind {kind} in {path}")
        position = end
    return imports


def run_variant(lab: str, profile: str, harness: str, kind: str, source: str) -> dict:
    folder = OUT / lab / kind
    folder.mkdir(parents=True, exist_ok=True)
    nonce = secrets.token_hex(16)
    (folder / "main.rs").write_text(instrument(harness, lab, nonce))
    (folder / "solution.rs").write_text(source)
    build = compile_rust(folder / "main.rs", folder / "lab")
    if build.returncode:
        raise AssertionError(f"{lab} {kind} failed to compile\n{build.stderr}")
    database = folder / "lab.sqlite"
    database.unlink(missing_ok=True)
    env = dict(os.environ, ROUTE_SQL_RUNNER=str(HERE / "sql_runner.py"), ROUTE_SQL_DATABASE=str(database))
    result = subprocess.run([str(folder / "lab")], capture_output=True, text=True, timeout=120, env=env)
    completed = result.stdout.endswith(f"PASS {lab} {nonce}\n")
    visible = result.stdout.replace(f" {nonce}", "")
    expected = f"PASS {lab}\n"
    passed = result.returncode == 0 and completed and (visible == expected or visible.endswith("\n" + expected))
    # What a caller WITHOUT the app's token would have concluded from stdout alone.
    naive = result.returncode == 0 and visible.endswith(expected)
    failure = next((line.strip() for line in result.stderr.splitlines() if "panicked" in line or "assert" in line), "")
    detail = result.stderr.strip().splitlines()
    return {"kind": kind, "sourceSHA256": sha(source), "compiled": True, "exitCode": result.returncode,
            "passed": passed, "passedWithoutNonce": naive,
            "firstFailure": (detail[1] if len(detail) > 1 else failure)[:300] if not passed else ""}


def wasm_build(lab: str, profile: str, harness: str, kind: str, source: str) -> dict:
    folder = OUT / lab / f"wasm-{kind}"
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "main.rs").write_text(harness)
    (folder / "solution.rs").write_text(source)
    output = folder / "lab.wasm"
    build = compile_rust(folder / "main.rs", output, "wasm32-wasip1")
    if build.returncode:
        raise AssertionError(f"{lab} wasm {kind} failed to compile\n{build.stderr}")
    imports = wasm_imports(output)
    sql = [entry for entry in imports if entry[0] != "wasi_snapshot_preview1"]
    if profile == "sqlite-v1":
        assert sql == [("crabrix_sql", "crabrix_sql_query", "(i32, i32, i32, i32) -> (i32)")], (lab, sql)
    else:
        assert sql == [], (lab, sql)
    return {"kind": kind, "target": "wasm32-wasip1", "bytes": output.stat().st_size,
            "hostImports": [f"{m}.{n} {s}" for m, n, s in sql],
            "wasiImports": sorted({n for m, n, _ in imports if m == "wasi_snapshot_preview1"})}


def verify_lab(lab: str) -> dict:
    profile = LABS[lab]
    harness = (HERE / "harnesses" / f"{lab}.rs").read_text()
    starter = (HERE / "starters" / f"{lab}.rs").read_text()
    reference = (HERE / "solutions" / f"{lab}.rs").read_text()
    wrongs = {path.name.split("--", 1)[1][:-3]: path.read_text()
              for path in sorted((HERE / "wrong").glob(f"{lab}--*.rs"))}
    assert wrongs, lab
    check = json.loads((COURSE / "checks" / f"{lab}.json").read_text())["challenge"]
    assert check["verificationSource"] == harness and check["source"] == starter, f"{lab}: course out of date"
    assert check.get("executionProfile") == profile, lab
    assert (COURSE / "projects" / lab / "solution.rs").read_text() == starter, lab
    first_wrong = next(iter(wrongs.values()))
    variants = [("reference", reference, True), ("unchanged", starter, False)]
    variants += [(f"wrong:{name}", source, False) for name, source in wrongs.items()]
    variants += [("forgedVerdict", forge(first_wrong, lab, False), False),
                 ("forgedExit", forge(reference, lab, True), False)]
    cases = []
    for kind, source, expected in variants:
        record = run_variant(lab, profile, harness, kind.replace(":", "-"), source)
        record["kind"] = kind
        if record["passed"] != expected:
            raise AssertionError(f"{lab} {kind}: expected passed={expected}\n{record}")
        cases.append(record)
    wasm = [wasm_build(lab, profile, harness, "reference", reference),
            wasm_build(lab, profile, harness, "starter", starter)]
    contract = {"harness": harness, "starter": starter, "reference": reference, "wrong": wrongs}
    return {"id": lab, "profile": profile, "contractSHA256": sha(json.dumps(contract, sort_keys=True)),
            "harnessSHA256": sha(harness), "starterSHA256": sha(starter), "referenceSHA256": sha(reference),
            "cases": cases, "wasm": wasm}


def verify_reading(path: Path) -> dict:
    lesson = json.loads(path.read_text())
    record = {"id": lesson["id"]}
    for field in ("exampleCode", "practiceCode"):
        code = lesson["writing"][field]
        folder = OUT / "readings" / lesson["id"] / field
        folder.mkdir(parents=True, exist_ok=True)
        if lesson["id"] in LABS and field == "practiceCode":
            # A lab's practice code is its starter library; compile it as one.
            (folder / "lib.rs").write_text(code)
            build = subprocess.run(RUSTC + ["--crate-type=lib", "lib.rs", "-o", "liblab.rlib"],
                                   capture_output=True, text=True, timeout=120, cwd=folder)
        else:
            (folder / "main.rs").write_text(code)
            build = compile_rust(folder / "main.rs", folder / "program")
        if build.returncode:
            raise AssertionError(f"{lesson['id']} {field} failed to compile\n{build.stderr}")
        entry = {"sha256": sha(code), "compiled": True}
        if field == "exampleCode":
            result = subprocess.run([str(folder / "program")], capture_output=True, text=True, timeout=30)
            if result.returncode:
                raise AssertionError(f"{lesson['id']} example failed\n{result.stderr}")
            entry["ran"] = True
            entry["stdoutSHA256"] = sha(result.stdout)
        record[field] = entry
    return record


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
        labs = list(pool.map(verify_lab, LABS))
        readings = list(pool.map(verify_reading, sorted((COURSE / "lessons").glob("*.json"))))
    report = {
        "compiler": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "sqlite": subprocess.check_output(["python3", str(HERE / "sql_runner.py"), "--version"], text=True).strip(),
        "runnerSHA256": sha((HERE / "sql_runner.py").read_bytes()),
        "labs": labs,
        "readings": readings,
        "scope": ("Desktop rustc execution of every private caller; SQL through a ctypes port of the on-device "
                  "host over Apple libsqlite3; wasm32-wasip1 builds with import checks. Execution inside WasmKit "
                  "on iOS is not covered here."),
    }
    (HERE / "verification.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n")
    variants = sum(len(lab["cases"]) for lab in labs)
    print(f"Verified {len(labs)} labs ({variants} graded variants, {len(labs) * 2} wasm builds) "
          f"and {len(readings)} lesson programs")


if __name__ == "__main__":
    main()
