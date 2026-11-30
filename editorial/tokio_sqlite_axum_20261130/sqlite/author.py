#!/usr/bin/env python3
"""Author courses/sqlite ("SQLite for Your App") from the editorial sources here.

Inputs:  content_a.py / content_b.py (prose), examples/*.rs (worked examples),
         practice/*.rs (planned-lesson practice code), harnesses/, starters/.
Outputs: courses/sqlite/{course,provenance,terms}.json, units/, lessons/, checks/,
         projects/<lab>/, media/<lesson>.png, then refreshed content digests.

Usage (from the repository root):
    python3 editorial/tokio_sqlite_axum_20261130/sqlite/author.py
    python3 editorial/tokio_sqlite_axum_20261130/sqlite/verify.py
"""
import json
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
COURSE = ROOT / "courses/sqlite"
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(ROOT / "tools"))

from content_a import LESSONS_A  # noqa: E402
from content_b import LESSONS_B  # noqa: E402
from complete_lesson_illustrations import render_rust  # noqa: E402

TODO = 'todo!("implement the contract")'
COURSE_META = {
    "id": "sqlite",
    "language": "en",
    "contentVersion": "1.0.0",
    "order": 11,
    "level": "INTERMEDIATE",
    "title": "SQLite for Your App",
    "subtitle": "Constraints, typed rows, upserts, migrations that keep data, and indexes you can prove",
    "systemImage": "cylinder.split.1x2.fill",
    "theme": "projects",
    "minimumAppVersion": "1.1.8",
    "requiredCapabilities": ["workflow-terminal-v1"],
}
UNITS = [
    ("sqlite-foundations", "Refresher: Data You Can Trust",
     "Your database in Crabrix, constraints, parameters and transactions"),
    ("sqlite-rows-relations", "Rows, Relations and Upserts",
     "Typed results, foreign keys and ON CONFLICT"),
    ("sqlite-migrations", "Schema Migrations", "Versioned changes that keep every row"),
    ("sqlite-indexes", "Indexes and Query Plans", "Read EXPLAIN QUERY PLAN and choose composite indexes"),
]
TERMS = [
    ("sqlite-database-file", "Database file", "sqlite-app-database",
     "One SQLite file, such as app.db, that holds every table; the terminal, your program and the database browser open the same file."),
    ("sqlite-constraint", "Constraint", "sqlite-schema-constraints",
     "A rule in CREATE TABLE (NOT NULL, CHECK, UNIQUE, REFERENCES) that SQLite enforces on every write, whoever sends it."),
    ("sqlite-strict-table", "STRICT table", "sqlite-schema-constraints",
     "A table declared STRICT: a value that cannot be converted to the column's declared type is rejected instead of stored as given."),
    ("sqlite-bound-parameter", "Bound parameter", "sqlite-bound-parameters",
     "A ?1 placeholder whose value is attached after the statement is compiled, so the value is never parsed as SQL."),
    ("sqlite-transaction", "Transaction", "sqlite-atomic-transfer",
     "Statements between BEGIN and COMMIT that take effect together or, after ROLLBACK, not at all."),
    ("sqlite-null", "NULL", "sqlite-typed-rows",
     "SQL's marker for a missing value. It is not an empty string, and it maps to None in Rust."),
    ("sqlite-foreign-key", "Foreign key", "sqlite-foreign-keys",
     "A REFERENCES constraint that rejects rows pointing at a missing parent and applies an ON DELETE action to children."),
    ("sqlite-upsert", "Upsert", "sqlite-upsert",
     "INSERT … ON CONFLICT DO UPDATE: insert a new row or update the existing one in place, in a single statement."),
    ("sqlite-migration", "Migration", "sqlite-migration-runner",
     "A numbered, append-only schema change, applied once per database and recorded in schema_migrations."),
    ("sqlite-table-rebuild", "Table rebuild", "sqlite-migrate-v2",
     "Create a new table, copy the rows with INSERT … SELECT, drop the old table and rename: the way to make changes ALTER TABLE cannot."),
    ("sqlite-query-plan", "Query plan", "sqlite-query-plans",
     "What EXPLAIN QUERY PLAN reports: full scans, index searches, covering indexes and temporary sorts."),
    ("sqlite-composite-index", "Composite index", "sqlite-composite-index",
     "An index on several columns, searchable from its leftmost column onward, that can also deliver rows already sorted."),
    ("sqlite-covering-index", "Covering index", "sqlite-composite-index",
     "An index that contains every column a query needs, so SQLite never reads the table itself."),
]
PROSE = ("summary", "explanation", "rule", "task", "success", "question", "feedback", "exampleCaption")


def save(path: Path, value) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def check_rules(lesson: dict) -> None:
    """The repository tests' per-lesson rules, applied before anything is written."""
    lid, writing, depth = lesson["id"], lesson["writing"], lesson["depth"]
    fields = [writing[key] for key in PROSE] + [depth[key] for key in ("misconception", "correction", "transferChallenge")]
    fields += [step["detail"] for step in depth["traceSteps"]]
    for text in fields:
        assert text.strip() and text.count("`") % 2 == 0, (lid, text[:80])
    recall = writing["recall"]
    assert len(recall) == 2 and len({card["question"] for card in recall}) == 2, lid
    for card in recall:
        assert set(card) <= {"question", "answer", "code"}, lid
        assert "core idea" not in card["question"].lower(), lid
        assert card["question"].strip() != writing["question"].strip(), lid
        assert len(card["answer"]) <= 400, (lid, len(card["answer"]))
        assert len(card.get("code", "").splitlines()) <= 12, lid
    assert 3 <= len(writing["answers"]) <= 4 and 0 <= writing["correctAnswer"] < len(writing["answers"]), lid
    assert len(writing["explanation"].split()) >= 180, (lid, len(writing["explanation"].split()))
    assert len(depth["traceSteps"]) == 3 and depth["connections"], lid
    assert all(c["direction"] in ("previous", "next") for c in depth["connections"]), lid


def build_lesson(source: dict, order: int) -> dict:
    lid = source["id"]
    lab = source.get("lab")
    practice = (HERE / "starters" / f"{lid}.rs") if lab else (HERE / "practice" / f"{lid}.rs")
    writing = {key: source[key] for key in ("summary", "rule", "explanation")}
    writing["exampleCode"] = (HERE / "examples" / f"{lid}.rs").read_text()
    writing["exampleCaption"] = source["exampleCaption"]
    writing["practiceCode"] = practice.read_text()
    for key in ("task", "success", "question", "answers", "correctAnswer", "feedback", "recall"):
        writing[key] = source[key]
    lesson = {
        "id": lid, "parentID": source["unit"], "order": order, "title": source["title"],
        "concept": source["concept"], "minutes": source["minutes"],
        "exerciseKind": "runnable" if lab else "planned",
        "writing": writing,
        "depth": {key: source[key] for key in ("misconception", "correction", "traceSteps",
                                               "transferChallenge", "connections")},
        "resources": source["resources"],
    }
    check_rules(lesson)
    return lesson


def lab_files(lesson: dict, lab: dict) -> None:
    lid = lesson["id"]
    starter = (HERE / "starters" / f"{lid}.rs").read_text()
    harness = (HERE / "harnesses" / f"{lid}.rs").read_text()
    expected = f"PASS {lid}\n"
    assert TODO in starter and harness.count(f'println!("PASS {lid}");') == 1, lid
    assert all(fragment in starter for fragment in lab["required"]), lid
    challenge = {
        "lessonID": lid, "patternID": lid, "projectName": f"{lid}-lab",
        "source": starter, "verificationSource": harness,
        "verificationCases": [{"kind": kind, "input": given, "expectedAnswer": answer}
                              for kind, given, answer in lab["cases"]],
        "expectedOutput": expected,
        "requiredSourceFragments": lab["required"],
        "forbiddenSourceFragments": [TODO],
        "executionProfile": lab["profile"],
    }
    evidence = {"kind": "algorithmChallenge", "expectedOutput": {"kind": "exact", "value": expected},
                "requiredSourceFragments": lab["required"], "forbiddenSourceFragments": [TODO]}
    save(COURSE / "checks" / f"{lid}.json", {"challenge": challenge, "evidence": evidence})
    project = COURSE / "projects" / lid
    save(project / "project.json", {"name": f"{lid}-lab", "entryFile": "solution.rs"})
    (project / "solution.rs").write_text(starter)
    database = ("The private caller runs against a fresh SQLite database created for each graded run "
                "(execution profile sqlite-v1); it is never your project's database."
                if lab["profile"] == "sqlite-v1" else
                "This lab is plain Rust (execution profile std-v1); no database is opened.")
    (project / "README.md").write_text(
        f"# {lesson['title']}\n\n{lesson['writing']['task']}\n\n"
        f"Success: {lesson['writing']['success']}\n\n{database} Run the lab from the lesson; "
        "the verification caller is supplied by the installed course and is not part of this project.\n")


def main() -> None:
    sources = LESSONS_A + LESSONS_B
    assert len({s["id"] for s in sources}) == len(sources) == 11
    if COURSE.exists():
        shutil.rmtree(COURSE)
    unit_lessons: dict[str, list[str]] = {uid: [] for uid, _, _ in UNITS}
    for source in sources:
        unit_lessons[source["unit"]].append(source["id"])
    positions = set()
    for source in sources:
        order = unit_lessons[source["unit"]].index(source["id"])
        lesson = build_lesson(source, order)
        positions.add(lesson["writing"]["correctAnswer"])
        if "lab" in source:
            lab_files(lesson, source["lab"])
        else:
            save(COURSE / "checks" / f"{lesson['id']}.json",
                 {"evidence": {"correctAnswer": lesson["writing"]["correctAnswer"], "kind": "reasoning"}})
        image = f"media/{lesson['id']}.png"
        render_rust(lesson, COURSE / image)
        lesson["illustration"] = {
            "path": image,
            "alt": f"Diagram for {lesson['title']}: a Rust code example flows to the lesson rule and the key observation.",
            "caption": lesson["writing"]["exampleCaption"],
        }
        save(COURSE / "lessons" / f"{lesson['id']}.json", lesson)
    assert positions == {0, 1, 2, 3}, positions
    for order, (uid, title, subtitle) in enumerate(UNITS):
        save(COURSE / "units" / f"{uid}.json", {
            "id": uid, "parentID": "sqlite", "order": order, "level": order + 1, "title": title,
            "subtitle": subtitle, "lessonIDs": unit_lessons[uid]})
    save(COURSE / "course.json", COURSE_META | {"unitIDs": [uid for uid, _, _ in UNITS]})
    save(COURSE / "provenance.json", {
        "contentVersion": COURSE_META["contentVersion"], "courseID": "sqlite",
        "editorialRevision": "tokio_sqlite_axum_20261130",
        "sourceURL": "https://github.com/sergii-ziborov/crabrix-courses"})
    save(COURSE / "terms.json", [
        {"description": description, "id": tid, "order": order, "term": term, "topic": topic}
        for order, (tid, term, topic, description) in enumerate(TERMS)])
    subprocess.run([sys.executable, str(ROOT / "tools/recompute_digests.py"), "sqlite"], cwd=ROOT, check=True)
    print(f"Authored courses/sqlite: {len(sources)} lessons in {len(UNITS)} units, "
          f"{sum('lab' in s for s in sources)} graded labs")


if __name__ == "__main__":
    main()
