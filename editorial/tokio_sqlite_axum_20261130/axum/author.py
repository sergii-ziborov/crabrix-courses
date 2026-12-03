#!/usr/bin/env python3
"""Author the Axum course tree (courses/axum) from content.py and the lab sources.

Re-running keeps existing illustrations and digests; afterwards run
tools/complete_lesson_illustrations.py and tools/recompute_digests.py axum.
Needs `cargo` (offline, with the pinned crates cached) to normalise Cargo.lock.
Since 1.2.0 every Cargo lab's check carries an app-private harness
(cargo-harness-v1) from cargo_harness/<id>.rs; see SPEC.md.
"""
import hashlib
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
COURSE = ROOT / "courses" / "axum"
sys.path.insert(0, str(HERE))
from content import LESSONS, TERMS, UNITS  # noqa: E402

REVISION = "tokio_sqlite_axum_20261130"
CONTENT_VERSION = "1.2.0"  # 1.0.0: 11 lessons; 1.1.0: 21 lessons in six units; 1.2.0: harnesses
MINIMUM_APP_VERSION = "1.2.3"  # first app with cargo-harness-v1
CAPABILITIES = ["workflow-terminal-v1", "cargo-harness-v1"]
CARGO_FILES = ["Cargo.toml", "Cargo.lock", "src/main.rs"]
STD_LAB = "axum-route-matching"
ROUTES = ('[("GET", "/tasks"), ("POST", "/tasks"), ("GET", "/tasks/{id}"), ("DELETE", "/tasks/{id}"), '
          '("GET", "/tasks/new"), ("GET", "/users/{user}/tasks/{id}"), ("GET", "/files/{*path}")]')
# (kind, method, path, expected status, expected captures); case 12 uses an empty table.
CASES = [
    ("visible", "GET", "/tasks/42", 200, [("id", "42")]),
    ("normalisation", "GET", "/tasks?limit=5", 200, []),
    ("semantic", "GET", "/tasks/new", 200, []),
    ("semantic", "POST", "/tasks/new", 405, []),
    ("semantic", "PUT", "/tasks/42", 405, []),
    ("boundary", "GET", "/tasks/", 404, []),
    ("semantic", "GET", "/users/ann/tasks/7", 200, [("user", "ann"), ("id", "7")]),
    ("semantic", "GET", "/files/docs/a.txt", 200, [("path", "docs/a.txt")]),
    ("boundary", "GET", "/files/", 404, []),
    ("semantic", "HEAD", "/tasks/9", 200, [("id", "9")]),
    ("adversarial", "GET", "/Tasks", 404, []),
    ("boundary", "GET", "/", 404, None),
]


def save(path: Path, value) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def load(path: Path):
    return json.loads(path.read_text(encoding="utf-8"))


def sha(text: str) -> str:
    return hashlib.sha256(text.encode()).hexdigest()


def src(folder: str, lid: str) -> str:
    return (HERE / folder / f"{lid}.rs").read_text(encoding="utf-8")


def success_line(lid: str) -> str:
    return f"{lid}: all checks passed"


def verdict(lid: str) -> str:
    return f"{lid}: verified"


def macros_called(source: str) -> list[str]:
    """Macro names invoked without a `::path` prefix, outside strings and comments."""
    code = re.sub(r'(?<!\w)r(#*)".*?"\1', '""', source, flags=re.S)
    code = re.sub(r'"(?:\\.|[^"\\])*"', '""', code)
    code = re.sub(r"//[^\n]*", "", code)
    return re.findall(r"(?<![:\w])([A-Za-z_]\w*)!(?!=)", code)


def cargo_harness(lid: str) -> dict:
    """The app-private check of a Cargo lab (docs/lesson-cargo-harness.md in
    the app repository): a child module with `use super::*;` and `pub fn run()`
    that prints its verdict exactly once, as its last output."""
    source = src("cargo_harness", lid)
    line = verdict(lid)
    literal = f'println!("{line}");'
    assert not any(c in line for c in '\n"\\{}'), line
    assert source.count(literal) == 1, (lid, "verdict must be printed exactly once")
    assert source.startswith("//!") and "\nuse super::*;\n" in source and "\npub fn run() {\n" in source, lid
    # A learner's macro_rules! must not be able to replace a harness macro:
    # every macro is a `::std::` path except the verdict, as the app requires.
    assert macros_called(source) == ["println"], (lid, macros_called(source))
    after = source[source.index(literal) + len(literal):]
    assert "print!" not in after and "println!" not in after, (lid, "verdict must be the last output")
    return {"source": source, "verdict": line}


def std_harness() -> tuple[str, list[dict]]:
    lines, cases = [], []
    for index, (kind, method, path, status, found) in enumerate(CASES, 1):
        table = "&ROUTES" if found is not None else "&[]"
        pairs = ", ".join(f'("{k}", "{v}")' for k, v in (found or []))
        call = f'solution::resolve({table}, "{method}", "{path}")'
        expected = f"({status}, caps(&[{pairs}]))"
        lines.append(f'assert_eq!({call}, {expected}, "case {index}");')
        shown = "[" + ", ".join(f'("{k}", "{v}")' for k, v in (found or [])) + "]"
        cases.append({"kind": kind, "input": call.replace("&ROUTES", "&routes"),
                      "expectedAnswer": f"({status}, {shown})"})
    harness = (
        "mod solution;\n"
        f"const ROUTES: [(&str, &str); 7] = {ROUTES};\n"
        "fn caps(pairs: &[(&str, &str)]) -> Vec<(String, String)> {\n"
        "    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()\n"
        "}\n"
        "fn main() {\n" + "\n".join(lines) + f'\nprintln!("PASS {STD_LAB}");\n}}\n'
    )
    return harness, cases


def cargo_lock(lid: str, project: Path) -> None:
    template = (HERE / "profile" / "Cargo.lock").read_text()
    (project / "Cargo.lock").write_text(template.replace('name = "axum-probe"', f'name = "{lid}"'))
    # Cargo sorts the root package among the registry entries; let Cargo itself
    # rewrite the order offline (no version changes), then --locked holds.
    subprocess.run(["cargo", "metadata", "--offline", "--format-version", "1",
                    "--manifest-path", str(project / "Cargo.toml")],
                   check=True, capture_output=True)
    assert not (project / "target").exists()


def check_prose(lesson: dict) -> None:
    lid, w, d = lesson["id"], lesson["writing"], lesson["depth"]
    fields = [w[k] for k in ("summary", "explanation", "rule", "task", "success", "question",
                             "feedback", "exampleCaption")]
    fields += [d["misconception"], d["correction"], d["transferChallenge"]]
    fields += [s["detail"] for s in d["traceSteps"]]
    for field in fields:
        assert field.count("`") % 2 == 0, (lid, field[:80])
    assert len(w["recall"]) == 2 and len({c["question"] for c in w["recall"]}) == 2, lid
    for card in w["recall"]:
        assert "core idea" not in card["question"].lower(), lid
        assert card["question"].strip() != w["question"].strip(), lid
        assert len(card["answer"]) <= 400, (lid, len(card["answer"]))
        assert len(card.get("code", "").splitlines()) <= 12, lid
        assert card["answer"].count("`") % 2 == 0 and card["question"].count("`") % 2 == 0, lid
    assert len(w["explanation"].split()) >= 200, (lid, len(w["explanation"].split()))
    assert 0 <= w["correctAnswer"] < len(w["answers"]), lid
    if lesson["exerciseKind"] == "runnable" and lid != STD_LAB:
        text = w["explanation"]
        for phrase in ("Local Cargo profile", "about two minutes", "gets warm", "Desktop only",
                       "Terminal practice", "`axum::serve`", "`#[tokio::main]`"):
            assert phrase in text, (lid, phrase)


def main() -> None:
    ids = [item["id"] for item in LESSONS]
    assert len(ids) == len(set(ids)) and all(i.startswith("axum-") for i in ids)
    for other in (ROOT / "courses").iterdir():
        if other.name != "axum" and (other / "lessons").is_dir():
            clash = {p.stem for p in (other / "lessons").glob("*.json")} & set(ids)
            assert not clash, clash
    previous = {}
    if COURSE.exists():
        for path in (COURSE / "lessons").glob("*.json"):
            previous[path.stem] = load(path)
        for folder in ("lessons", "checks", "units", "projects"):
            shutil.rmtree(COURSE / folder, ignore_errors=True)
    by_unit = {u["id"]: [l for l in LESSONS if l["unit"] == u["id"]] for u in UNITS}
    assert sum(map(len, by_unit.values())) == len(LESSONS)

    std_check, cases = std_harness()
    (HERE / "harness").mkdir(exist_ok=True)
    (HERE / "harness" / f"{STD_LAB}.rs").write_text(std_check)
    contracts = {"std": [], "cargo": []}

    for position, item in enumerate(LESSONS):
        lid, kind = item["id"], item["kind"]
        unit_lessons = by_unit[item["unit"]]
        example = src("examples", lid)
        if kind == "cargo":
            practice = src("starters", lid)
        elif kind == "std":
            practice = src("starters", lid)
        else:
            practice = item["practiceCode"]
        connections = []
        if position > 0:
            before = LESSONS[position - 1]
            connections.append({"direction": "previous", "title": before["title"], "concept": before["concept"]})
        if position + 1 < len(LESSONS):
            after = LESSONS[position + 1]
            connections.append({"direction": "next", "title": after["title"], "concept": after["concept"]})
        recall = []
        for card in item["recall"]:
            recall.append({k: card[k] for k in ("question", "answer", "code") if k in card})
        lesson = {
            "id": lid, "parentID": item["unit"], "order": unit_lessons.index(item),
            "title": item["title"], "concept": item["concept"], "minutes": item["minutes"],
            "exerciseKind": "planned" if kind == "planned" else "runnable",
            "writing": {
                "summary": item["summary"], "rule": item["rule"],
                "explanation": "\n\n".join(item["explanation"]),
                "exampleCode": example, "exampleCaption": item["exampleCaption"],
                "practiceCode": practice, "task": item["task"], "success": item["success"],
                "question": item["question"], "answers": item["answers"],
                "correctAnswer": item["correctAnswer"], "feedback": item["feedback"],
                "recall": recall,
            },
            "depth": {
                "misconception": item["misconception"], "correction": item["correction"],
                "traceSteps": [{"title": t, "detail": d} for t, d in item["traceSteps"]],
                "transferChallenge": item["transferChallenge"], "connections": connections,
            },
            "resources": item["resources"],
        }
        old = previous.get(lid, {})
        if old.get("illustration"):
            lesson["illustration"] = old["illustration"]
        if old.get("contentDigest"):
            lesson["contentDigest"] = old["contentDigest"]
        check_prose(lesson)
        save(COURSE / "lessons" / f"{lid}.json", lesson)

        project = COURSE / "projects" / lid
        if kind == "cargo":
            (project / "src").mkdir(parents=True, exist_ok=True)
            manifest = (HERE / "profile" / "Cargo.toml.in").read_text().replace("@NAME@", lid)
            (project / "Cargo.toml").write_text(manifest)
            (project / "src" / "main.rs").write_text(practice)
            save(project / "project.json", {"name": f"{lid}-lab", "entryFile": "src/main.rs"})
            cargo_lock(lid, project)
            harness = cargo_harness(lid)
            save(COURSE / "checks" / f"{lid}.json", {"evidence": {
                "kind": "compilerRun",
                "expectedOutput": {"kind": "contains", "value": success_line(lid)},
                "requiresSourceChange": True, "requiredFiles": CARGO_FILES,
                "harness": harness}})
            contracts["cargo"].append({
                "id": lid, "successLine": success_line(lid), "verdict": harness["verdict"],
                "starterSHA256": sha(practice), "referenceSHA256": sha(src("solutions", lid)),
                "wrongSHA256": sha(src("wrong", lid)), "exampleSHA256": sha(example),
                "harnessSHA256": sha(harness["source"])})
        elif kind == "std":
            starter = practice
            reference = src("solutions", lid)
            mutant = src("wrong", lid)
            output = f"PASS {lid}\n"
            challenge = {
                "lessonID": lid, "patternID": lid, "projectName": f"{lid}-lab",
                "source": starter, "verificationSource": std_check, "verificationCases": cases,
                "expectedOutput": output, "requiredSourceFragments": ["pub fn resolve"],
                "forbiddenSourceFragments": ['todo!("implement the contract")'],
                "executionProfile": "std-v1"}
            save(COURSE / "checks" / f"{lid}.json", {"challenge": challenge, "evidence": {
                "kind": "algorithmChallenge",
                "expectedOutput": {"kind": "exact", "value": output},
                "requiredSourceFragments": challenge["requiredSourceFragments"],
                "forbiddenSourceFragments": challenge["forbiddenSourceFragments"]}})
            project.mkdir(parents=True, exist_ok=True)
            (project / "solution.rs").write_text(starter)
            save(project / "project.json", {"name": f"{lid}-lab", "entryFile": "solution.rs"})
            (project / "README.md").write_text(
                f"# {item['title']}\n\n{item['task']}\n\n"
                "The private verification caller is supplied by the installed lesson. It runs "
                "on the device in the std-v1 profile, without crates; its twelve cases were "
                "cross-checked against a real Axum 0.8.9 Router on desktop.\n")
            contracts["std"].append({
                "id": lid, "profile": "std-v1", "reference": reference, "starter": starter,
                "mutant": mutant, "harness": std_check, "reading": example,
                "expectedOutput": output})
        else:
            save(COURSE / "checks" / f"{lid}.json",
                 {"evidence": {"kind": "reasoning", "correctAnswer": item["correctAnswer"]}})

    for order, unit in enumerate(UNITS):
        path = COURSE / "units" / f"{unit['id']}.json"
        value = {"id": unit["id"], "parentID": "axum", "order": order, "level": unit["level"],
                 "title": unit["title"], "subtitle": unit["subtitle"],
                 "lessonIDs": [l["id"] for l in by_unit[unit["id"]]]}
        save(path, value)
    course_path = COURSE / "course.json"
    course = {
        "id": "axum", "language": "en", "order": 12, "level": "ADVANCED",
        "title": "Axum: Routers, State and Extractors",
        "subtitle": "Build and test HTTP services in memory on iPhone, then serve them on desktop",
        "systemImage": "point.3.connected.trianglepath.dotted", "theme": "projects",
        "contentVersion": CONTENT_VERSION, "minimumAppVersion": MINIMUM_APP_VERSION,
        "requiredCapabilities": CAPABILITIES,
        "unitIDs": [u["id"] for u in UNITS]}
    if course_path.exists() and "contentDigest" in load(course_path):
        course["contentDigest"] = load(course_path)["contentDigest"]
    save(course_path, course)
    save(COURSE / "provenance.json", {
        "contentVersion": CONTENT_VERSION, "courseID": "axum", "editorialRevision": REVISION,
        "sourceURL": "https://github.com/sergii-ziborov/crabrix-courses"})
    save(COURSE / "terms.json", [
        {"id": tid, "order": 400 + index, "topic": topic, "term": term, "description": text}
        for index, (tid, topic, term, text) in enumerate(TERMS)])
    for _, topic, _, _ in TERMS:
        assert topic in ids, topic
    save(HERE / "lab-contracts.json", contracts)
    print(f"Authored {len(LESSONS)} lessons in {len(UNITS)} units: "
          f"{len(contracts['cargo'])} Cargo labs, {len(contracts['std'])} std-v1 lab")


if __name__ == "__main__":
    main()
