#!/usr/bin/env python3
"""Render the Axum lesson maps with tools/complete_lesson_illustrations.py's renderer.

The worked examples start with a rustfmt-wrapped `use` block that would fill the
eleven-line code panel, so the excerpt skips leading imports. Lesson text is not
changed; only the PNG and the standard illustration fields are written.

axum-why-axum gets a measurement chart instead of a code map: four small bar
panels (one scale each, no shared axis) drawn from evidence/why-axum-20261201/
summary.json, Axum in the accent colour and the other servers in gray, every
row labelled by name and value so identity never depends on colour.
"""
import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "tools"))
from complete_lesson_illustrations import (  # noqa: E402
    BG, BOLD, FONT, MINT, MUTED, WHITE, font, paragraph, render_rust)

COURSE = ROOT / "courses" / "axum"
BENCH = HERE / "evidence" / "why-axum-20261201" / "summary.json"
WHY = "axum-why-axum"
OTHER = "#8aa1b5"  # de-emphasis gray; CVD and 3:1 contrast checked on the panel colour
PANEL = "#0b223a"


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


def bench_panels() -> list[tuple[str, str, list[float], list[str]]]:
    table = json.loads(BENCH.read_text())["table"]
    order = ("axum", "express", "next")

    def values(key: str) -> list[float]:
        return [float(table[key][name]) for name in order]

    rps, rss = values("requestsPerSecond"), values("peakRssUnderLoadMB")
    cpu, cold = values("cpuSecondsFor20000Requests"), values("coldStartMedianMs")
    return [
        ("Requests per second", "higher is better", rps, [f"{v:,.0f}" for v in rps]),
        ("Peak memory under load", "lower is better", rss, [f"{v:g} MB" for v in rss]),
        ("CPU time for 20,000 requests", "lower is better", cpu, [f"{v:.2f} s" for v in cpu]),
        ("Median cold start", "lower is better", cold, [f"{v:g} ms" for v in cold]),
    ]


def render_benchmark(lesson: dict, output: Path) -> None:
    names = ["Axum 0.8.9", "Express 5.3.0", "Next.js 15.5.29"]
    panels = bench_panels()
    panel_height, top = 236, 330
    height = top + len(panels) * (panel_height + 26) + 190
    image = Image.new("RGB", (1200, height), BG)
    d = ImageDraw.Draw(image)
    d.rounded_rectangle((28, 28, 1172, height - 28), radius=42, outline="#31516a", width=3)
    d.rounded_rectangle((74, 74, 1126, 144), radius=28, fill="#153954")
    d.text((107, 90), "CRABRIX  /  LESSON MAP", font=font(BOLD, 35), fill=MINT)
    d.text((82, 177), lesson["title"], font=font(BOLD, 66), fill=WHITE)
    paragraph(d, "GET /api/hello on one Mac: what each server costs at run time",
              85, 262, 1020, 34, MUTED, 1)
    label_face, value_face = font(FONT, 32), font(BOLD, 32)
    bar_left, bar_right = 380, 905
    y = top
    for title, direction, numbers, shown in panels:
        d.rounded_rectangle((78, y, 1122, y + panel_height), radius=28, fill=PANEL,
                            outline="#42617b", width=3)
        d.text((120, y + 22), title, font=font(BOLD, 34), fill=WHITE)
        d.text((120 + d.textlength(title, font=font(BOLD, 34)) + 18, y + 30), direction,
               font=font(FONT, 26), fill=MUTED)
        largest = max(numbers)
        for row, (name, number, text) in enumerate(zip(names, numbers, shown)):
            row_y = y + 82 + row * 48
            d.text((120, row_y), name, font=label_face, fill=WHITE if row == 0 else MUTED)
            width = max(6, round((bar_right - bar_left) * number / largest))
            colour = MINT if row == 0 else OTHER
            d.rounded_rectangle((bar_left, row_y + 6, bar_left + width, row_y + 30), radius=4,
                                fill=colour)
            d.text((bar_left + width + 14, row_y), text, font=value_face,
                   fill=WHITE if row == 0 else MUTED)
        d.line((bar_left, y + 76, bar_left, y + 82 + 3 * 48 - 6), fill="#42617b", width=2)
        y += panel_height + 26
    note = ("ApacheBench: 20,000 requests, 50 concurrent, no keep-alive, warm run. "
            "Apple M4, macOS 27.2, 1 December 2026. Next.js page rendering was not "
            "measured: runtime cost for one JSON route, not a verdict.")
    paragraph(d, note, 85, y + 10, 1030, 30, MUTED, 4, 8)
    output.parent.mkdir(parents=True, exist_ok=True)
    image.save(output, optimize=True)


def bench_alt() -> str:
    parts = []
    for title, _, _, shown in bench_panels():
        parts.append(f"{title}: Axum {shown[0]}, Express {shown[1]}, Next.js {shown[2]}")
    return ("Bar chart of one JSON endpoint measured on an Apple M4 Mac. " + "; ".join(parts) + ".")


def main() -> None:
    for path in sorted((COURSE / "lessons").glob("*.json")):
        lesson = json.loads(path.read_text(encoding="utf-8"))
        image = f"media/{lesson['id']}.png"
        if lesson["id"] == WHY:
            render_benchmark(lesson, COURSE / image)
            lesson["illustration"] = {
                "path": image,
                "alt": bench_alt(),
                "caption": "Measured on one Mac with one JSON endpoint: requests per second, "
                           "peak memory, CPU time and cold start for Axum, Express and Next.js.",
            }
        else:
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
