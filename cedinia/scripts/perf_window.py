"""The perf scenarios of examples/perf_scenarios.rs driven through the control socket of the REAL window (a phone sized
one): the window shows every step, the GPU renderer and the real event loop are in the numbers. Writes steps.tsv next to
the capture of the app (messages.tsv, frames.jsonl). Touch input: flicks are drags with a duration, which glide on.
Usage: perf_window.py BINARY OUT_DIR [--results N] [--tool SLUG]... [--window WxH]"""

import argparse
import sys
import time
from collections.abc import Callable
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "zelazo" / "tools" / "perf"))
from driver import Recorder, log, run

WHEEL_STEPS = 100
WHEEL_DELTA = 160.0
FLICKS = 20
FLICK_MS = 120
GLIDE_SECONDS = 0.4
TAPS = 8
FLICK_FROM = (200.0, 650.0)
FLICK_TO = (200.0, 250.0)
SCAN_TIMEOUT_SECONDS = 300.0
SCAN_POLL_SECONDS = 0.05
SETTLE_SECONDS = 0.3
FOUND_PREFIX = "Found"
STATUS_KEY = "top-status"
SELECT_MODES = ("all", "invert", "except-one")
IMAGE_TOOLS = ("similar-images", "similar-videos")
NAV = ("nav-directories", "nav-settings", "nav-tools", "nav-settings", "nav-tools")
TOOLS = (
    "duplicates",
    "empty-folders",
    "similar-images",
    "empty-files",
    "temporary-files",
    "big-files",
    "broken-files",
    "bad-extensions",
    "same-music",
    "bad-names",
    "exif-remover",
    "similar-videos",
    "disk-usage",
    "file-search",
)
PHASE_TEXT = {
    "home_flick": "flicking the list of tool cards on the home screen",
    "open_tool": "opening the tool from its card",
    "scan_click": "pressing the scan button",
    "scan_wait": "waiting for the scan to put its results in the list",
    "wheel_scroll": "turning the wheel over the list",
    "flick": "flicking the result list with a finger",
    "scroll_to_end": "dragging the list to its end",
    "scroll_to_top": "dragging the list back to the top",
    "tap_row": "tapping rows (checks them)",
    "select_open": "opening the selection sheet",
    "select_apply": "SELECTING rows (checking them)",
    "gallery_toggle": "switching the list to the gallery and back",
    "gallery_flick": "flicking the gallery",
    "compare_open": "opening the compare view of a group",
    "delete_open": "opening the delete question",
    "delete_confirm": "DELETING the checked rows (the mock, nothing on disk)",
    "nav": "the screens of the bottom bar",
    "query": "typing into the File Search query",
    "search_sort": "sorting the table of File Search",
    "disk_enter": "entering a folder of Disk Usage",
}


def flick(rec: Recorder, phase: str, *, up: bool) -> None:
    start, end = (FLICK_FROM, FLICK_TO) if up else (FLICK_TO, FLICK_FROM)
    rec.act(
        phase,
        "swipe",
        **{
            "from": {"point": {"x": start[0], "y": start[1]}},
            "to": {"point": {"x": end[0], "y": end[1]}},
            "ms": FLICK_MS,
        },
    )
    time.sleep(GLIDE_SECONDS)


def summary_text(rec: Recorder) -> str:
    ok, result = rec.window.call("tree", {"within": {"key": STATUS_KEY}, "text": True})
    if not ok:
        return ""
    return " ".join(str(node.get("text", "")) for node in result["nodes"] if node.get("text"))


def open_and_scan(rec: Recorder, tool: str) -> None:
    for _ in range(FLICKS // 4):
        flick(rec, "home_flick", up=True)
    rec.click("open_tool", f"home-card-{tool}")
    time.sleep(SETTLE_SECONDS)
    rec.click("scan_click", f"tool-{tool}-scan")
    seen: list[str] = []

    def finished() -> bool:
        seen[:] = [summary_text(rec)]
        return seen[0].startswith(FOUND_PREFIX)

    rec.wait_for("scan_wait", finished, SCAN_TIMEOUT_SECONDS, SCAN_POLL_SECONDS)
    log(f"{tool}: scan finished, summary: {seen[0] if seen else ''!r}")


def scroll(rec: Recorder, tool: str) -> None:
    list_key = f"tool-{tool}-results"
    for _ in range(WHEEL_STEPS):
        rec.act("wheel_scroll", "scroll", target={"key": list_key}, dx=0.0, dy=WHEEL_DELTA)
    for step in range(FLICKS):
        flick(rec, "flick", up=step % 4 != 3)
    rec.act("scroll_to_end", "scroll", target={"key": list_key}, dx=0.0, dy=1e12)
    rec.act("scroll_to_top", "scroll", target={"key": list_key}, dx=0.0, dy=-1e12)


def taps_and_sheets(rec: Recorder, tool: str) -> None:
    for key in rec.present([f"tool-{tool}-item-{index}-open" for index in range(TAPS)]):
        rec.click("tap_row", key)
    for mode in SELECT_MODES:
        rec.click("select_open", f"tool-{tool}-select")
        if not rec.click_if_present("select_apply", f"tool-{tool}-select-{mode}"):
            rec.escape("select_apply")


def gallery_and_compare(rec: Recorder, tool: str) -> None:
    if tool not in IMAGE_TOOLS:
        return
    if rec.click_if_present("gallery_toggle", "gallery-toggle"):
        for _ in range(FLICKS // 2):
            flick(rec, "gallery_flick", up=True)
        rec.click("gallery_toggle", "gallery-toggle")
    if rec.click_if_present("compare_open", f"compare-{tool}"):
        for mode in ("split", "overlay", "diff", "side"):
            rec.click_if_present("compare_open", f"compare-mode-{mode}")
        rec.escape("compare_open")


def delete(rec: Recorder, tool: str) -> None:
    rec.click("select_open", f"tool-{tool}-select")
    rec.click_if_present("select_apply", f"tool-{tool}-select-all")
    rec.click_if_present("delete_open", f"tool-{tool}-delete")
    rec.click_if_present("delete_confirm", "delete-confirm")
    time.sleep(SETTLE_SECONDS)


def screens(rec: Recorder) -> None:
    for key in NAV:
        rec.click("nav", key)
        time.sleep(SETTLE_SECONDS)


def run_tool(rec: Recorder, tool: str) -> None:
    rec.group = tool
    open_and_scan(rec, tool)
    scroll(rec, tool)
    if tool == "file-search":
        for query in ("f", "fi", "file", "file_0", "file_00"):
            rec.act("query", "focus", target={"key": "file-search-text"})
            rec.act("query", "type_text", target={"key": "file-search-text"}, text=query)
            time.sleep(SETTLE_SECONDS)
        for sort in ("name", "size", "modified", "path"):
            rec.click_if_present("search_sort", f"file-search-sort-{sort}")
    if tool != "disk-usage":
        taps_and_sheets(rec, tool)
        gallery_and_compare(rec, tool)
    else:
        for index in range(3):
            rec.click_if_present("disk_enter", f"tool-{tool}-item-{index}-open")
            time.sleep(SETTLE_SECONDS)
    screens(rec)
    rec.click_if_present("open_tool", f"home-card-{tool}")
    if tool not in ("disk-usage", "file-search"):
        delete(rec, tool)


def scenario(tools: list[str]) -> Callable[[Recorder], None]:
    def run_all(rec: Recorder) -> None:
        for tool in tools:
            log(f"=== {tool} ===")
            started = time.time()
            run_tool(rec, tool)
            rec.end()
            rec.phase = ""
            log(f"{tool}: done in {time.time() - started:.1f}s")

    return run_all


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("binary")
    parser.add_argument("out", type=Path)
    parser.add_argument("--results", type=int, default=300_000)
    parser.add_argument("--tool", action="append", default=[])
    parser.add_argument("--window", default="400x800")
    args = parser.parse_args()
    unknown = [tool for tool in args.tool if tool not in TOOLS]
    if unknown:
        sys.exit(f"no tool {unknown}; the tools are {', '.join(TOOLS)}")
    run(
        args.binary,
        args.out,
        ["--mock", "--results", str(args.results), "--window", args.window],
        PHASE_TEXT,
        scenario(args.tool or list(TOOLS)),
    )


main()
