#!/usr/bin/env python3
"""Render the Axum lesson maps with tools/complete_lesson_illustrations.py's renderer.

The worked examples start with a rustfmt-wrapped `use` block that would fill the
eleven-line code panel, so the excerpt skips leading imports. Lesson text is not
changed; only the PNG and the standard illustration fields are written.
"""
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "tools"))
from complete_lesson_illustrations import render_rust  # noqa: E402

COURSE = ROOT / "courses" / "axum"


def without_imports(code: str) -> str:
    lines = code.splitlines()
    index, in_use = 0, False
    while index < len(lines):
        line = lines[index].strip()
        if in_use:
            in_use = not line.endswith(";")
        elif line.startswith("use ") or line.startswith("//!"):
            in_use = line.startswith("use ") and not line.endswith(";")
        elif line:
            break
        index += 1
    return "\n".join(lines[index:]) + "\n"


def main() -> None:
    for path in sorted((COURSE / "lessons").glob("*.json")):
        lesson = json.loads(path.read_text(encoding="utf-8"))
        image = f"media/{lesson['id']}.png"
        shown = json.loads(json.dumps(lesson))
        shown["writing"]["exampleCode"] = without_imports(lesson["writing"]["exampleCode"])
        render_rust(shown, COURSE / image)
        lesson["illustration"] = {
            "path": image,
            "alt": f"Diagram for {lesson['title']}: a Rust code example flows to the lesson rule and the key observation.",
            "caption": lesson["writing"]["exampleCaption"],
        }
        path.write_text(json.dumps(lesson, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print("Rendered", len(list((COURSE / "lessons").glob("*.json"))), "Axum lesson maps")


if __name__ == "__main__":
    main()
