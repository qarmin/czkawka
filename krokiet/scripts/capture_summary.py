"""Prints what a `just capture` session recorded: the slowest messages and frames. Usage: capture_summary.py DIR"""

import json
import sys
from pathlib import Path

TOP = 10


def messages(directory: Path) -> None:
    rows = []
    for line in (directory / "messages.tsv").read_text().splitlines()[1:]:
        at, took, text = line.split("\t", 2)
        rows.append((int(at), int(took), text))
    print(f"messages: {len(rows)} (all of them, in order, in messages.tsv)")
    for at, took, text in sorted(rows, key=lambda row: -row[1])[:TOP]:
        print(f"  {took / 1000:9.2f} ms update  at {at / 1000:8.2f} s  {text}")


def frames(directory: Path) -> None:
    rows = [json.loads(line) for line in (directory / "frames.jsonl").read_text().splitlines() if line]
    print(f"frames: {len(rows)}")
    if not rows:
        return
    totals = sorted(row["total_us"] for row in rows)
    for name, share in (("median", 0.5), ("p95", 0.95), ("max", 1.0)):
        print(f"  {name:6} {totals[min(int(len(totals) * share), len(totals) - 1)] / 1000:8.2f} ms")
    print("  slowest frames (stages in us):")
    for row in sorted(rows, key=lambda row: -row["total_us"])[:TOP]:
        frame = row["frame"]
        painted = frame.get("painted") or {}
        stages = " ".join(f"{name}={value}" for name, value in frame["stages"].items())
        print(
            f"  {row['total_us'] / 1000:9.2f} ms at {row['wall_ms'] / 1000:8.2f} s  {stages} "
            f"paint={painted.get('paint_us', 0)} present={painted.get('present_us', 0)}"
        )


def main() -> None:
    directory = Path(sys.argv[1])
    messages(directory)
    frames(directory)


main()
