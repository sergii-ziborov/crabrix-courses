#!/usr/bin/env python3
"""Write the `tokio` CoursePack sources from the lesson modules and lab files.

Run from anywhere: python3 editorial/tokio_sqlite_axum_20261130/tokio/author.py
(Pillow is needed for the lesson maps, so run it without -I.)

The script writes courses/tokio/{course,provenance,terms}.json, units, lessons,
checks and the Cargo starter projects (starters/<id>.rs becomes
projects/<id>/src/main.rs). Every lab check carries its app-private harness
(cargo-harness-v1): harness/<id>.rs becomes evidence.harness.source with the
verdict "<id>: verified". It then renders a lesson-map PNG for every lesson
with the same renderer tools/complete_lesson_illustrations.py uses, so the
course arrives with its illustrations. Run tools/recompute_digests.py tokio
afterwards. Existing contentDigest values are kept until that refresh.
"""

import importlib
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tools"))
COURSE_ID = "tokio"
ROOT = REPO / "courses" / COURSE_ID
SOURCE_SHA = "fa7040cc3c404e3c0bfb1ab67f65e46abf8200fa"
REVISION = "tokio_sqlite_axum_20261130"
CONTENT_VERSION = "1.2.0"
MINIMUM_APP_VERSION = "1.2.3"
CAPABILITIES = ["workflow-terminal-v1", "cargo-harness-v1"]

UNITS = [
    ("tokio-runtime-tasks", "Runtime and Tasks",
     "Why Tokio, the runtime you build yourself, and owning every task and its failures",
     ["tokio-why-tokio", "tokio-runtime-block-on", "tokio-task-handles", "tokio-joinset-failures"]),
    ("tokio-queues-limits", "Queues and Limits",
     "Bound the queue, measure where the producer waits, cap work in flight, batch the writes",
     ["tokio-bounded-channel", "tokio-measure-backpressure", "tokio-semaphore-concurrency",
      "tokio-channel-batching"]),
    ("tokio-stopping", "Stopping Safely",
     "Signal shutdown, survive dropped futures, keep the one thread free",
     ["tokio-watch-shutdown", "tokio-cancel-safety", "tokio-blocking-in-async"]),
    ("tokio-shared-state", "Shared State",
     "Locks across .await, readers and writers, wake-ups, and one-time initialization",
     ["tokio-mutex-across-await", "tokio-rwlock-config", "tokio-notify-wakeups",
      "tokio-once-cell-init"]),
    ("tokio-patterns", "Fan-out, Pools and Retries",
     "Broadcast to many subscribers, share work among workers, retry within a budget",
     ["tokio-broadcast-fanout", "tokio-worker-pool", "tokio-retry-budget"]),
    ("tokio-production", "Requests, Debugging and the Final Lab",
     "Reply channels, stuck tasks, the desktop runtime, and the full pipeline",
     ["tokio-oneshot-reply", "tokio-stuck-task-debugging", "tokio-desktop-runtime",
      "tokio-producer-consumer-lab"]),
]

MODULES = ["lessons_runtime", "lessons_queues", "lessons_stopping", "lessons_shared",
           "lessons_patterns", "lessons_capstone"]

# Connections that leave this course (first lesson's previous step).
OUTSIDE_PREVIOUS = ("Runtimes", "Why async needs an executor")

TERMS = [
    ("tokio-block-on", "Runtime::block_on", "Runs one future to completion on the calling thread and polls spawned tasks while it waits.", "tokio-runtime-block-on"),
    ("tokio-yield-now", "yield_now", "Hands the thread back to the scheduler once, so other tasks on a current-thread runtime get a turn.", "tokio-runtime-block-on"),
    ("tokio-join-handle", "JoinHandle", "Awaits one spawned task's result; dropping it detaches the task instead of cancelling it.", "tokio-task-handles"),
    ("tokio-joinset", "JoinSet", "Owns a group of tasks, yields results in completion order and aborts them all when dropped.", "tokio-task-handles"),
    ("tokio-bounded-mpsc", "mpsc::channel(n)", "A queue with n slots: send waits when it is full, so a fast producer is slowed to the consumer's pace.", "tokio-bounded-channel"),
    ("tokio-receiver-close", "Receiver::close", "Refuses every later send but keeps queued messages receivable, so a shutdown can drain.", "tokio-bounded-channel"),
    ("tokio-try-send-full", "TrySendError::Full", "try_send's answer when every slot is taken; the message is handed back to the caller.", "tokio-measure-backpressure"),
    ("tokio-owned-permit", "OwnedSemaphorePermit", "A semaphore permit that can move into a task and returns its capacity when dropped.", "tokio-semaphore-concurrency"),
    ("tokio-watch", "watch channel", "Holds one latest value; receivers wait for a change with changed(), a natural stop flag.", "tokio-watch-shutdown"),
    ("tokio-cancel-safe", "Cancel safety", "A future is cancel-safe when dropping it at an await loses nothing it already took.", "tokio-cancel-safety"),
    ("tokio-cooperative", "Cooperative scheduling", "A task gives the thread back only at an await that waits; code between awaits is never interrupted.", "tokio-blocking-in-async"),
    ("tokio-oneshot", "oneshot channel", "Carries exactly one value, typically the reply to one request.", "tokio-oneshot-reply"),
    ("tokio-weak-sender", "WeakSender", "A sender handle that does not keep the channel open; upgrade it only when you must send.", "tokio-stuck-task-debugging"),
    ("tokio-select", "select!", "Desktop macro that waits for the first ready branch and drops the other futures.", "tokio-desktop-runtime"),
    ("tokio-async-runtime", "Async runtime", "Polls futures as tasks and drives I/O and timers; Rust ships none, and Axum, Tonic and reqwest run on Tokio.", "tokio-why-tokio"),
    ("tokio-join-error", "JoinError", "Why a task produced no value: it was cancelled, or on a desktop it panicked.", "tokio-joinset-failures"),
    ("tokio-task-id", "task::Id", "Identifies a task; AbortHandle::id and JoinError::id map completion-order results back to names.", "tokio-joinset-failures"),
    ("tokio-recv-many", "recv_many", "Waits for one message, then appends every queued message up to a limit to a buffer.", "tokio-channel-batching"),
    ("tokio-async-mutex", "tokio::sync::Mutex", "An async mutex whose guard may be held across .await; waiters get the lock in FIFO order.", "tokio-mutex-across-await"),
    ("tokio-rwlock", "RwLock", "Many readers or one writer; Tokio's is fair, so a waiting writer is not starved by later readers.", "tokio-rwlock-config"),
    ("tokio-notify", "Notify", "Wakes waiting tasks without carrying data; notify_one stores one permit when nobody waits.", "tokio-notify-wakeups"),
    ("tokio-once-cell", "OnceCell", "A cell set once by an async initializer that one caller runs while the others wait.", "tokio-once-cell-init"),
    ("tokio-broadcast", "broadcast channel", "Every receiver gets every value; send never waits, and a receiver that falls behind gets Lagged(n).", "tokio-broadcast-fanout"),
    ("tokio-fan-in", "Fan-in", "Many tasks send into clones of one Sender; the collector ends when every clone is dropped.", "tokio-worker-pool"),
    ("tokio-retry-budget", "Retry budget", "A shared limit on retries across all calls, so an outage does not multiply the load.", "tokio-retry-budget"),
]

CARGO_TOML = """[package]
name="{name}"
version="0.1.0"
edition="2024"
[dependencies]
tokio={{version="=1.54.1",default-features=false,features=["rt","sync"]}}
"""

# The exact graph format of the shipped concurrency Tokio projects.
CARGO_LOCK = """# Generated by Crabrix for the prepared registry graph.
version = 3

[[package]]
name = "pin-project-lite"
version = "0.2.17"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "a89322df9ebe1c1578d689c92318e070967d1042b512afbe49518723f4e6d5cd"

[[package]]
name = "{name}"
version = "0.1.0"
dependencies = [ "tokio 1.54.1" ]

[[package]]
name = "tokio"
version = "1.54.1"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "b52fd3255258d26fac7264ab5a76b53c13367136dc011d3d6ad4f8ed070396a3"
dependencies = [ "pin-project-lite 0.2.17" ]
"""

PROFILE = (
    "Local Cargo profile: open the supplied project in Crabrix. Explicitly prepare its pinned "
    "Cargo packages once on each device; after that Run, Debug and the terminal's `cargo test` "
    "compile and execute on the device without a backend. The project includes Cargo.lock. "
    "Tokio 1.54.1 is built with default-features=false and only rt/sync. The current-thread "
    "builder needs no runtime attribute macro. This profile supplies cooperative concurrency, "
    "not native threads, timers, sockets, OS signals or CPU parallelism, and a panic aborts the "
    "whole program. The lesson completes when Run prints `{marker}`; the starter stops at a "
    "`todo!()` or a deliberate bug, so it cannot pass unchanged."
)

PROSE_WRITING = ("summary", "explanation", "rule", "task", "success", "question", "feedback",
                 "exampleCaption")
PROSE_DEPTH = ("misconception", "correction", "transferChallenge")


def ordered_like(value, existing):
    """Keep an existing file's key order (recursively); new keys follow, sorted."""
    if isinstance(value, dict):
        old = existing if isinstance(existing, dict) else {}
        keys = [k for k in old if k in value] + sorted(k for k in value if k not in old)
        return {k: ordered_like(value[k], old.get(k)) for k in keys}
    if isinstance(value, list):
        return [ordered_like(v, existing[i] if isinstance(existing, list) and i < len(existing) else None)
                for i, v in enumerate(value)]
    return value


def save(path: Path, value) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    existing = json.loads(path.read_text(encoding="utf-8")) if path.exists() else None
    path.write_text(json.dumps(ordered_like(value, existing), indent=2, ensure_ascii=False) + "\n",
                    encoding="utf-8")


def keep(path: Path, key: str) -> dict:
    if path.exists():
        old = json.loads(path.read_text(encoding="utf-8"))
        if key in old:
            return {key: old[key]}
    return {}


def marker(lid: str) -> str:
    return f"{lid}: ok"


def verdict(lid: str) -> str:
    return f"{lid}: verified"


def harness(lid: str) -> dict:
    """The app-private check (crabrix-poc docs/lesson-cargo-harness.md). The app
    rewrites its single `println!("<verdict>");` to carry a per-attempt nonce."""
    source = (HERE / "harness" / f"{lid}.rs").read_text(encoding="utf-8")
    text = verdict(lid)
    assert not any(c in text for c in '\n"\\{}'), lid
    assert source.count(f'println!("{text}");') == 1, lid
    assert source.startswith("//!") and "\nuse super::*;\n" in source and "\npub fn run() {\n" in source, lid
    return {"source": source, "verdict": text}


def check_rules(lesson: dict) -> None:
    """The stricter rules from tests/ that apply to a normal course."""
    lid = lesson["id"]
    writing, depth = lesson["writing"], lesson["depth"]
    prose = [writing[k] for k in PROSE_WRITING] + [depth[k] for k in PROSE_DEPTH]
    prose += [step["detail"] for step in depth["traceSteps"]] + writing["answers"]
    for text in prose:
        assert text.strip(), lid
        assert text.count("`") % 2 == 0, (lid, text[:80])
    recall = writing["recall"]
    assert len(recall) == 2, lid
    questions = [card["question"] for card in recall]
    assert len(set(questions)) == 2, lid
    for card in recall:
        assert "core idea" not in card["question"].lower(), lid
        assert card["question"].strip() != writing["question"].strip(), lid
        assert len(card["answer"]) <= 400, (lid, len(card["answer"]))
        assert len(card.get("code", "").splitlines()) <= 12, lid
        assert card["question"].count("`") % 2 == 0 and card["answer"].count("`") % 2 == 0, lid
    assert 3 <= len(writing["answers"]) <= 4, lid
    assert 0 <= writing["correctAnswer"] < len(writing["answers"]), lid
    assert "fn main()" in writing["exampleCode"], lid
    if lesson["exerciseKind"] == "runnable":
        assert "Local Cargo profile" in writing["explanation"], lid
        assert "Terminal practice:" in writing["explanation"], lid


def lesson_json(lesson: dict, unit_id: str, order: int, previous, following, path: Path) -> dict:
    explanation = list(lesson["explanation"])
    if lesson["lab"]:
        explanation.append(PROFILE.format(marker=marker(lesson["id"])))
    connections = []
    if previous:
        connections.append({"direction": "previous", "title": previous[0], "concept": previous[1]})
    if following:
        connections.append({"direction": "next", "title": following[0], "concept": following[1]})
    result = {
        "id": lesson["id"], "parentID": unit_id, "order": order, "title": lesson["title"],
        "concept": lesson["concept"], "minutes": lesson["minutes"],
        "exerciseKind": "runnable" if lesson["lab"] else "planned",
        "writing": {
            "summary": lesson["summary"], "rule": lesson["rule"],
            "explanation": "\n\n".join(explanation),
            "exampleCode": lesson["example"], "exampleCaption": lesson["example_caption"],
            "practiceCode": lesson["practice"], "task": lesson["task"],
            "success": lesson["success"], "question": lesson["question"],
            "answers": lesson["answers"], "correctAnswer": lesson["correct"],
            "feedback": lesson["feedback"], "recall": lesson["recall"],
        },
        "depth": {
            "misconception": lesson["misconception"], "correction": lesson["correction"],
            "traceSteps": [{"title": t, "detail": d} for t, d in lesson["trace"]],
            "transferChallenge": lesson["transfer"], "connections": connections,
        },
        "illustration": {
            "path": f"media/{lesson['id']}.png",
            "alt": f"Diagram for {lesson['title']}: a Rust code example flows to the lesson rule and the key observation.",
            "caption": lesson["example_caption"],
        },
    }
    result.update(keep(path, "contentDigest"))
    check_rules(result)
    return result


def check_json(lesson: dict) -> dict:
    if not lesson["lab"]:
        return {"evidence": {"kind": "reasoning", "correctAnswer": lesson["correct"]}}
    return {"evidence": {
        "kind": "compilerRun",
        "expectedOutput": {"kind": "contains", "value": marker(lesson["id"])},
        "requiresSourceChange": True,
        "requiredFiles": ["Cargo.toml", "Cargo.lock", "src/main.rs"],
        "harness": harness(lesson["id"]),
    }}


def write_project(lid: str) -> None:
    root = ROOT / "projects" / lid
    starter = (HERE / "starters" / f"{lid}.rs").read_text(encoding="utf-8")
    solution = (HERE / "solutions" / f"{lid}.rs").read_text(encoding="utf-8")
    assert marker(lid) in solution and starter != solution, lid
    (root / "src").mkdir(parents=True, exist_ok=True)
    (root / "src" / "main.rs").write_text(starter, encoding="utf-8")
    (root / "Cargo.toml").write_text(CARGO_TOML.format(name=lid), encoding="utf-8")
    (root / "Cargo.lock").write_text(CARGO_LOCK.format(name=lid), encoding="utf-8")
    save(root / "project.json", {"name": f"{lid}-lab", "entryFile": "src/main.rs"})


def main() -> None:
    lessons = {}
    for name in MODULES:
        for lesson in importlib.import_module(name).LESSONS:
            assert lesson["id"] not in lessons
            lessons[lesson["id"]] = lesson
    ordered = [lid for *_, ids in UNITS for lid in ids]
    assert sorted(ordered) == sorted(lessons), set(ordered) ^ set(lessons)
    labs = sorted(lid for lid, lesson in lessons.items() if lesson["lab"])
    assert labs == sorted(path.stem for path in (HERE / "harness").glob("*.rs")), labs
    save(ROOT / "course.json", {
        "id": COURSE_ID, "language": "en", "contentVersion": CONTENT_VERSION, "order": 10,
        "level": "ADVANCED", "title": "Tokio in Practice",
        "subtitle": "Why Tokio, bounded queues, shared state, fan-out, shutdown without lost messages, and stuck-task debugging",
        "systemImage": "bolt.horizontal.circle.fill", "theme": "concurrency",
        "minimumAppVersion": MINIMUM_APP_VERSION, "requiredCapabilities": CAPABILITIES,
        "unitIDs": [unit for unit, *_ in UNITS], **keep(ROOT / "course.json", "contentDigest"),
    })
    save(ROOT / "provenance.json", {
        "sourceURL": "https://github.com/sergii-ziborov/crabrix-courses", "sourceSHA": SOURCE_SHA,
        "courseID": COURSE_ID, "contentVersion": CONTENT_VERSION, "editorialRevision": REVISION,
    })
    save(ROOT / "terms.json", [
        {"id": tid, "order": 2100 + index, "term": term, "description": description, "topic": topic}
        for index, (tid, term, description, topic) in enumerate(TERMS)
    ])
    from complete_lesson_illustrations import render_rust
    for unit_order, (unit_id, title, subtitle, lesson_ids) in enumerate(UNITS):
        unit_path = ROOT / "units" / f"{unit_id}.json"
        save(unit_path, {"id": unit_id, "parentID": COURSE_ID, "order": unit_order,
                         "level": unit_order + 1, "title": title, "subtitle": subtitle,
                         "lessonIDs": lesson_ids, **keep(unit_path, "contentDigest")})
        for order, lid in enumerate(lesson_ids):
            lesson = lessons[lid]
            index = ordered.index(lid)
            previous = (OUTSIDE_PREVIOUS if index == 0 else
                        (lessons[ordered[index - 1]]["title"], lessons[ordered[index - 1]]["concept"]))
            following = (None if index == len(ordered) - 1 else
                         (lessons[ordered[index + 1]]["title"], lessons[ordered[index + 1]]["concept"]))
            path = ROOT / "lessons" / f"{lid}.json"
            value = lesson_json(lesson, unit_id, order, previous, following, path)
            save(path, value)
            save(ROOT / "checks" / f"{lid}.json", check_json(lesson))
            if lesson["lab"]:
                write_project(lid)
            render_rust(value, ROOT / value["illustration"]["path"])
    print(f"Wrote {len(lessons)} lessons in {len(UNITS)} units to {ROOT.relative_to(REPO)}")


if __name__ == "__main__":
    main()
