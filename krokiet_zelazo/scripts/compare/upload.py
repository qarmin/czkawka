#!/usr/bin/env python3
"""Sends the screens of Krokiet (Slint) and of the zelazo port to data_storer as two snapshots that it compares (peers).

python3 upload.py --variant dark <krokiet dir> <zelazo dir> [--variant light <krokiet dir> <zelazo dir>] [--project NAME]

Everything goes in one request and ends on one comparison page: --variant KEY=VALUE (or just VALUE for `theme`) can be
repeated, also with the same value for several directories (the screens and the widget gallery). Each variant becomes a
`filters` entry of its screens (`home/main--dark.png` with `{"theme": "dark"}`), which the page offers as a select.

The address is read from DATA_STORER (host:port), else 127.0.0.1:8787 and the docker gateway are tried.
"""

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
import urllib.request
import zipfile
from pathlib import Path

DEFAULT_PROJECT = "czkawka-krokiet-screens"
DEFAULT_FILTER_KEY = "theme"
GALLERY_PREFIX = "widget_gallery"
GALLERY_GROUP = "gallery"
IMPLEMENTATIONS = (("krokiet", "slint"), ("zelazo", "zelazo"))


def find_server() -> str:
    candidates = [os.environ.get("DATA_STORER"), "127.0.0.1:8787"]
    route = subprocess.run(["ip", "route"], capture_output=True, text=True).stdout.split()
    if "default" in route:
        candidates.append(f"{route[route.index('via') + 1]}:8787")
    for host in filter(None, candidates):
        try:
            urllib.request.urlopen(f"http://{host}/api/projects", timeout=3).read()
            return host
        except OSError:
            continue
    sys.exit("no data_storer answered, set DATA_STORER=host:port")


def screen_key(name: str, variant: str) -> str:
    group, _, rest = name.partition("__")
    if rest.startswith(GALLERY_PREFIX):
        group = GALLERY_GROUP
    return f"{group}/{rest}--{variant}" if rest else f"{name}--{variant}"


def parse_variant(text: str) -> tuple[str, str]:
    key, separator, value = text.partition("=")
    return (key, value) if separator else (DEFAULT_FILTER_KEY, key)


def git(*args: str) -> str:
    return subprocess.run(["git", *args], capture_output=True, text=True).stdout.strip()


def pack(root: Path, archive: Path) -> None:
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as bundle:
        for path in sorted(root.rglob("*")):
            if path.is_file():
                bundle.write(path, path.relative_to(root))


def send(host: str, project: str, archive: Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["curl", "-sS", "-F", f"file=@{archive}", f"http://{host}/api/projects/{project}/uploads"],
        capture_output=True,
        text=True,
    )


def send(host: str, project: str, archive: Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["curl", "-sS", "-F", f"file=@{archive}", f"http://{host}/api/projects/{project}/uploads"],
        capture_output=True,
        text=True,
    )


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--variant", nargs=3, action="append", metavar=("VALUE", "KROKIET", "ZELAZO"), required=True)
    parser.add_argument("--project", default=DEFAULT_PROJECT)
    parser.add_argument("--tag", default="")
    options = parser.parse_args()

    revision = git("rev-parse", "--short", "HEAD") or "unknown"
    if git("status", "--porcelain"):
        revision += "-dirty"
    branch = git("rev-parse", "--abbrev-ref", "HEAD")
    with tempfile.TemporaryDirectory() as work:
        root = Path(work) / "upload"
        snapshots = []
        for index, (directory, implementation) in enumerate(IMPLEMENTATIONS):
            screens = {}
            for variant, *sources in options.variant:
                filter_key, value = parse_variant(variant)
                for image in sorted(Path(sources[index]).glob("*.png")):
                    key = screen_key(image.stem, value)
                    target = root / directory / f"{key}.png"
                    target.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy(image, target)
                    screens[key] = {"filters": {filter_key: value}}
            (root / directory / "screens.json").write_text(json.dumps(screens, indent=2))
            snapshot = {
                "dir": directory,
                "rev": revision,
                "implementation": implementation,
                "branch": branch,
                "source": "agent",
                "properties": {"window": "1100x900"},
            }
            if options.tag and index == 1:
                snapshot["tag"] = options.tag
            snapshots.append(snapshot)
        manifest = {"version": 2, "snapshots": snapshots, "auto_compare": True}
        (root / "data_storer.json").write_text(json.dumps(manifest, indent=2))
        archive = Path(work) / "upload.zip"
        pack(root, archive)
        host = find_server()
        result = send(host, options.project, archive)
    print(result.stdout or result.stderr)
    print(f"project page: http://{host}/projects/{options.project}")


if __name__ == "__main__":
    main()
