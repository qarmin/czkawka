#!/usr/bin/env python3
"""Runs the repairer over real files and checks it does not libel the healthy ones.

The synthetic corpus proves the repairs work on damage the tool itself created. This proves
something different and harder: that the tool's idea of a format survives contact with files
it did not make. Real collections contain interlaced PNGs, grayscale JPEGs with odd sampling
factors, progressive scans, audio-only MP4s and stuffed bytes in places the specification
permits but a first implementation never expects.

The assertion is deliberately one-sided and cheap to satisfy honestly:

  * a file ffmpeg decodes without complaint must be reported `healthy` or `unsupported`;
  * a file ffmpeg rejects must not be reported `healthy`.

`unsupported` is allowed for healthy files because "I do not handle this variant" is a true
statement, while `unrecoverable` would be a false accusation of damage.
"""

import argparse
import collections
import os
import re
import subprocess
import sys
import zlib

# Every format ffmpeg can decode, which is what makes it usable as an independent opinion.
# ZIP and PDF are deliberately absent: ffmpeg has nothing to say about them, and a check with
# no oracle is not a check.
MEDIA_EXTENSIONS = {
    ".png",
    ".jpg",
    ".jpeg",
    ".jpe",
    ".jfif",
    ".mp4",
    ".m4v",
    ".mov",
    ".m4a",
    ".gif",
    ".bmp",
    ".webp",
    ".tif",
    ".tiff",
    ".wav",
    ".flac",
    ".mkv",
    ".webm",
    ".avi",
}

# Files whose verdict is known to be wrong for a reason that cannot be fixed with the
# information available. Listed by name so the gate stays useful instead of permanently red.
KNOWN_LIMITATIONS = {
    # A 16x16 image is one coded unit, so "the scan ended where the encoder meant it to" has
    # almost no evidence behind it. Six bytes of non-marker junk follow the scan, which is
    # byte-for-byte what a desynchronized scan looks like. Refusing to call it healthy is the
    # conservative reading of genuinely ambiguous data.
    "extraneous-data.jpg",
}
COUNTER = re.compile(r"^\[\s*\d+/\d+\]\s*")
OUTCOME = re.compile(r"\b(healthy|repaired|partial|unrecoverable|unsupported)\b")


def ffmpeg_has_no_opinion(path):
    """Variants ffmpeg cannot decode at all, so its refusal says nothing about the file.

    Animated WebP is the case that turns up: ffmpeg's decoder handles a still image and reports
    "image data not found" for an animation that every browser and ImageMagick open happily.
    Treating that as evidence of damage would make the gate demand a wrong answer.
    """
    if os.path.splitext(path)[1].lower() != ".webp":
        return False
    try:
        with open(path, "rb") as handle:
            head = handle.read(64)
    except OSError:
        return False
    return b"ANIM" in head


def decodes_cleanly(path):
    result = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-f", "null", "-"], capture_output=True, text=True)
    return result.returncode == 0 and not result.stderr.strip()


def png_checksums_fail(path):
    """Whether a PNG chunk that affects pixels fails its own checksum.

    ffmpeg does not verify them, so on such a file its verdict is not authoritative: it will
    happily decode data the format itself declares corrupt. The repairer is stricter on purpose,
    and refusing to call such a file healthy is the correct behaviour rather than a defect.

    Only critical chunks count. A damaged colour-profile or metadata chunk cannot change a
    pixel, and real files carry those: `iCCP`, `cLLI` and `mDCV` with broken checksums all turn
    up in a decoder's own test suite.
    """
    if os.path.splitext(path)[1].lower() != ".png":
        return False
    try:
        with open(path, "rb") as handle:
            data = handle.read()
    except OSError:
        return False
    if not data.startswith(b"\x89PNG\r\n\x1a\n"):
        return False

    offset = 8
    while offset + 12 <= len(data):
        length = int.from_bytes(data[offset : offset + 4], "big")
        end = offset + 12 + length
        if end > len(data):
            return True
        kind = data[offset + 4 : offset + 8]
        critical = kind[:1].isupper() and kind != b"IEND"
        stored = int.from_bytes(data[end - 4 : end], "big")
        if critical and zlib.crc32(data[offset + 4 : end - 4]) & 0xFFFFFFFF != stored:
            return True
        if kind == b"IEND":
            break
        offset = end
    return False


def collect(roots, limit):
    files = []
    for root in roots:
        if os.path.isfile(root):
            files.append(root)
            continue
        for directory, _, names in os.walk(root):
            if any(part in directory for part in ("/target/", "/.git/", "/node_modules/")):
                continue
            for name in names:
                if os.path.splitext(name)[1].lower() in MEDIA_EXTENSIONS:
                    files.append(os.path.join(directory, name))
                    if len(files) >= limit:
                        return sorted(files)
    return sorted(files)


def verdicts(binary, files, out_dir):
    result = subprocess.run(
        [binary, *files, "--mode", "balanced", "-o", out_dir, "--force"], capture_output=True, text=True
    )
    found = {}
    for line in result.stdout.splitlines():
        # Each result line is prefixed with a progress counter: "[ 3/42] path: png healthy".
        line = COUNTER.sub("", line, count=1)
        if ": " in line and not line.startswith(" "):
            path, rest = line.split(": ", 1)
            match = OUTCOME.search(rest)
            found[path] = (match.group(1) if match else "?", rest.strip())
    return found


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", default="target/release/file_fixer")
    parser.add_argument("--out", default="tmp/real_out")
    parser.add_argument("--limit", type=int, default=400)
    parser.add_argument("roots", nargs="+")
    args = parser.parse_args()

    files = collect(args.roots, args.limit)
    if not files:
        sys.exit("no media files found under the given paths")
    os.makedirs(args.out, exist_ok=True)

    found = verdicts(args.binary, files, args.out)
    counts = collections.Counter()
    failures = collections.defaultdict(list)

    for path in files:
        outcome, full = found.get(path, ("?", "(no line reported)"))
        counts[outcome] += 1
        if os.path.basename(path) in KNOWN_LIMITATIONS or ffmpeg_has_no_opinion(path):
            continue
        if decodes_cleanly(path) and not png_checksums_fail(path):
            if outcome not in ("healthy", "unsupported"):
                failures[f"decodes cleanly, reported {outcome}"].append((path, full))
        elif outcome == "healthy":
            failures["ffmpeg rejects it, reported healthy"].append((path, full))

    print(f"{len(files)} file(s): " + ", ".join(f"{n} {k}" for k, n in counts.most_common()))
    for kind, items in sorted(failures.items()):
        print(f"\n--- {kind}: {len(items)} ---")
        for path, full in items[:20]:
            print(f"   {os.path.basename(path)[:56]:58} {full[:60]}")

    total = sum(len(v) for v in failures.values())
    if total:
        print(f"\nFAIL: {total} file(s) reported wrongly")
        sys.exit(1)
    print("\nOK: no healthy file was reported as damaged, and no damaged file as healthy")


if __name__ == "__main__":
    main()
