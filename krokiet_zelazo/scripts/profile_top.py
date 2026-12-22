"""Top functions of a presymbolicated samply profile (tmp/capture/<time>/ or tmp/profiles): inclusive and self sample counts per thread.

usage: python3 -I scripts/profile_top.py <dir-or-profile.json.gz> [thread-name-substring] [top]
"""

import bisect
import collections
import gzip
import json
import sys
from pathlib import Path

DEFAULT_TOP = 30
MAIN = "krokiet_zelazo"


def load(arg: str) -> tuple[dict, dict]:
    path = Path(arg)
    if path.is_dir():
        path = path / "profile.json.gz"
    profile = json.load(gzip.open(path))
    sidecar = json.load(open(str(path).removesuffix(".gz").removesuffix(".json") + ".json.syms.json"))
    return profile, sidecar


def symbolizer(profile: dict, sidecar: dict):
    strings = sidecar["string_table"]
    tables = {}
    for entry in sidecar["data"]:
        rows = sorted(entry["symbol_table"], key=lambda row: row["rva"])
        tables[entry["debug_name"]] = ([row["rva"] for row in rows], rows)
    libs = profile["libs"]

    def name(lib_index: int | None, rva: int) -> str:
        if lib_index is None or lib_index < 0:
            return "[unknown]"
        lib = libs[lib_index]
        table = tables.get(lib["debugName"])
        if table is None:
            return f"[{lib['name']}]"
        starts, rows = table
        at = bisect.bisect_right(starts, rva) - 1
        if at < 0 or rva >= rows[at]["rva"] + rows[at]["size"]:
            return f"[{lib['name']}]"
        return strings[rows[at]["symbol"]]

    return name


def report(thread: dict, name, top: int) -> None:
    frames, funcs, resources = thread["frameTable"], thread["funcTable"], thread["resourceTable"]
    stacks, samples = thread["stackTable"], thread["samples"]
    cache: dict[int, str] = {}

    def frame_name(index: int) -> str:
        if index not in cache:
            resource = funcs["resource"][frames["func"][index]]
            lib = resources["lib"][resource] if resource is not None and resource >= 0 else None
            cache[index] = name(lib, frames["address"][index])
        return cache[index]

    own, inclusive = collections.Counter(), collections.Counter()
    for stack in samples["stack"]:
        leaf, seen = True, set()
        while stack is not None:
            label = frame_name(stacks["frame"][stack])
            if leaf:
                own[label] += 1
                leaf = False
            if label not in seen:
                inclusive[label] += 1
                seen.add(label)
            stack = stacks["prefix"][stack]
    print(f"===== {thread.get('name')} ({samples['length']} samples)")
    print("-- inclusive")
    for label, count in inclusive.most_common(top):
        print(f"{count:6} {label[:160]}")
    print("-- self")
    for label, count in own.most_common(top // 2):
        print(f"{count:6} {label[:160]}")


def main() -> None:
    profile, sidecar = load(sys.argv[1])
    wanted = sys.argv[2] if len(sys.argv) > 2 else MAIN
    top = int(sys.argv[3]) if len(sys.argv) > 3 else DEFAULT_TOP
    name = symbolizer(profile, sidecar)
    threads = sorted(profile["threads"], key=lambda thread: -thread["samples"]["length"])
    for thread in [thread for thread in threads if wanted in (thread.get("name") or "")][:1]:
        report(thread, name, top)


main()
