"""The perf scenarios of examples/perf_scenarios.rs driven through the control socket of the REAL window: the window
shows every step, the GPU renderer and the real event loop are in the numbers. Writes steps.tsv (same columns as the
harness run, stage columns 0) next to the capture of the app (messages.tsv, frames.jsonl).
Usage: perf_window.py BINARY OUT_DIR [--results N] [--tool KEY]... [--window WxH]"""

import argparse
import sys
import time
from collections.abc import Callable
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "zelazo" / "tools" / "perf"))
from driver import Json, Recorder, log, run

WHEEL_STEPS = 150
WHEEL_DELTA = 240.0
HOVER_STEPS = 200
CLICK_STEPS = 25
VISIBLE_ROWS = 14
LIST_X = 520.0
LIST_TOP = 140.0
LIST_BOTTOM = 700.0
SCAN_TIMEOUT_SECONDS = 300.0
SCAN_POLL_SECONDS = 0.05
AFTER_SWITCH_SECONDS = 0.3
SUMMARY_KEY = "summary-text"
FLAT_TOOLS = (
    "duplicate_files",
    "empty_folders",
    "big_files",
    "empty_files",
    "temporary_files",
    "similar_images",
    "similar_videos",
    "music_duplicates",
    "invalid_symlinks",
    "broken_files",
    "bad_extensions",
    "bad_names",
    "exif_remover",
    "video_optimizer",
    "file_search",
    "disk_usage",
)

PHASE_TEXT = {
    "tool_select": "switching to the tool (the old results are parked, one frame, then the new tool)",
    "scan_click": "pressing Scan",
    "scan_wait": "waiting for the scan to put its results in the list",
    "wheel_scroll": "turning the mouse wheel over the list",
    "scroll_to_end": "dragging the list to its end",
    "scroll_to_top": "dragging the list back to the top",
    "hover_rows": "moving the mouse over the rows",
    "wheel_and_hover": "turning the wheel and moving the mouse over the rows in turns",
    "row_click": "clicking rows",
    "checkbox_click": "clicking the checkboxes of rows",
    "reset": "closing what is open (Escape)",
    "open_settings": "opening Settings",
    "close_settings": "closing Settings",
    "open_tool-settings": "opening the settings of the tool",
    "close_tool-settings": "closing the settings of the tool",
    "open_about": "opening About",
    "close_about": "closing About",
    "panel_toggle": "showing and hiding the message and left panels",
    "tool_switch_away": "switching to another tool with the results kept",
    "tool_switch_back": "switching back to the tool with the results",
    "sort_open": "opening the Sort menu",
    "sort_apply": "SORTING the whole list",
    "select_open": "opening the Select menu",
    "select_apply": "SELECTING rows (checking them)",
    "delete_open": "opening the delete question",
    "delete_confirm": "DELETING the checked rows (the mock, nothing on disk)",
    "mode_switch": "switching between the treemap and the rings",
    "zoom_escape": "leaving a zoomed folder",
}


def point(x: float, y: float) -> dict[str, Json]:
    return {"point": {"x": x, "y": y}}


def list_point(step: int, steps: int) -> dict[str, Json]:
    return point(240.0 + (step % 7) * 90.0, LIST_TOP + step / steps * (LIST_BOTTOM - LIST_TOP))


def summary_text(rec: Recorder) -> str:
    ok, result = rec.window.call("tree", {"within": {"key": SUMMARY_KEY}, "text": True})
    if not ok:
        return ""
    return " ".join(str(node.get("text", "")) for node in result["nodes"] if node.get("text"))


def scan(rec: Recorder) -> None:
    rec.click("scan_click", "scan")
    seen: list[str] = []

    def finished() -> bool:
        seen[:] = [summary_text(rec)]
        return seen[0].startswith(("Found", "Measured"))

    rec.wait_for("scan_wait", finished, SCAN_TIMEOUT_SECONDS, SCAN_POLL_SECONDS)
    log(f"{rec.group}: scan finished, summary: {seen[0] if seen else ''!r}")


def scroll_and_hover(rec: Recorder, list_key: str) -> None:
    for _ in range(WHEEL_STEPS):
        rec.act("wheel_scroll", "scroll", target=point(LIST_X, 400.0), dx=0.0, dy=WHEEL_DELTA)
    rec.act("scroll_to_end", "scroll", target={"key": list_key}, dx=0.0, dy=1e12)
    rec.act("scroll_to_top", "scroll", target={"key": list_key}, dx=0.0, dy=-1e12)
    for step in range(HOVER_STEPS):
        rec.act("hover_rows", "hover", target=list_point(step, HOVER_STEPS))
    for step in range(HOVER_STEPS // 2):
        rec.act("wheel_and_hover", "scroll", target=point(LIST_X, 400.0), dx=0.0, dy=WHEEL_DELTA / 2)
        rec.act("wheel_and_hover", "hover", target=list_point(step, HOVER_STEPS // 2))
    rec.act("scroll_to_top", "scroll", target={"key": list_key}, dx=0.0, dy=-1e12)


def clicks_and_menus(rec: Recorder, tool: str) -> None:
    for step in range(CLICK_STEPS):
        rec.act("row_click", "click", target=list_point(step, CLICK_STEPS))
    rec.escape("reset")
    keys = [f"results-{tool}-row-{row}-checkbox" for row in range(1, VISIBLE_ROWS + 1)]
    for key in rec.present(keys):
        rec.click("checkbox_click", key)
    rec.escape("reset")


def chrome(rec: Recorder, tool: str) -> None:
    for open_key, close_key in (("settings", "settings-ok"), ("tool-settings", "subsettings-ok")):
        if rec.present([open_key]):
            rec.click(f"open_{open_key}", open_key)
            rec.click(f"close_{open_key}", close_key)
    rec.click("open_about", "logo")
    rec.escape("close_about")
    for key in ("show-messages", "show-messages", "left-toggle", "left-toggle"):
        rec.click("panel_toggle", key)
    other = "empty_folders" if tool == "big_files" else "big_files"
    rec.click("tool_switch_away", f"tool-{other}")
    rec.click("tool_switch_back", f"tool-{tool}")
    time.sleep(AFTER_SWITCH_SECONDS)


def sort_select_delete(rec: Recorder) -> None:
    for mode in (1, 2, 0):
        if not rec.present(["sort"]):
            break
        rec.click("sort_open", "sort")
        rec.click("sort_apply", f"sort-menu-{mode}")
    for mode in (0, 1, 2):
        rec.click("select_open", "select")
        rec.click("select_apply", f"select-menu-{mode}")
    rec.click("delete_open", "delete")
    rec.click("delete_confirm", "dialog-ok")


def disk_usage(rec: Recorder) -> None:
    for mode, other in (("disk-treemap", "disk-rings"), ("disk-rings", "disk-treemap")):
        for step in range(HOVER_STEPS):
            rec.act(f"hover_{mode}", "hover", target=list_point(step, HOVER_STEPS))
        for step in range(CLICK_STEPS):
            rec.act(f"click_{mode}", "click", target=list_point(step, CLICK_STEPS))
        for step in range(CLICK_STEPS // 5):
            rec.act(f"zoom_{mode}", "click", target=list_point(step, CLICK_STEPS // 5), clicks=2)
            rec.escape("zoom_escape")
        rec.click("mode_switch", other)


def run_tool(rec: Recorder, tool: str) -> None:
    rec.group = tool
    rec.click("tool_select", f"tool-{tool}")
    time.sleep(AFTER_SWITCH_SECONDS)
    scan(rec)
    if tool == "disk_usage":
        disk_usage(rec)
        chrome(rec, tool)
        return
    scroll_and_hover(rec, f"results-{tool}-list")
    clicks_and_menus(rec, tool)
    chrome(rec, tool)
    sort_select_delete(rec)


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
    parser.add_argument("--results", type=int, default=2_000_000)
    parser.add_argument("--tool", action="append", default=[])
    parser.add_argument("--window", default="1100x760")
    args = parser.parse_args()
    run(
        args.binary,
        args.out,
        ["--mock", "--results", str(args.results), "--window", args.window],
        PHASE_TEXT,
        scenario(args.tool or list(FLAT_TOOLS)),
    )


main()
