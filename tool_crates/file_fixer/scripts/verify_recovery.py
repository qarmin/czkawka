#!/usr/bin/env python3
"""End-to-end check that repaired files contain original content and nothing else.

Generates a damaged corpus from healthy inputs, repairs it, then decodes both the original
and every result with ffmpeg - an implementation that shares no code with the repairer, so a
bug in our own decoding cannot hide behind itself.

Comparison happens on raw planes, never on converted RGB. Chroma upsampling in swscale takes
a different path depending on image height, so an RGB comparison of a cropped JPEG reports
differences across the whole image even when every stored coefficient is identical. Comparing
the Y, U and V planes at their native resolution measures the data instead of the scaler.

Exits non-zero when a lossless-mode result contains content that was not in the original.
"""

import argparse
import math
import os
import re
import shutil
import subprocess
import sys

LOSSLESS_MODES = {"safe", "balanced"}
JPEG_EXTENSIONS = {".jpg", ".jpeg", ".jpe", ".jfif"}
VIDEO_EXTENSIONS = {".mp4", ".m4v", ".mov"}

# Cutting inter-coded video leaves a short boundary whose decode differs: the last frames
# before the cut reference frames that now lie beyond it, so the decoder conceals them. The
# stored packets are byte-identical. Differences are tolerated only inside this trailing
# window; anywhere earlier they are a real defect.
EDGE_TOLERANCE_FRAMES = 3

# Horizontal and vertical chroma subsampling for the formats a JPEG decodes to.
SUBSAMPLING = {
    "yuvj420p": (2, 2),
    "yuv420p": (2, 2),
    "yuvj422p": (2, 1),
    "yuv422p": (2, 1),
    "yuvj444p": (1, 1),
    "yuv444p": (1, 1),
    "yuvj440p": (1, 2),
    "yuv440p": (1, 2),
    "gray": (1, 1),
}


def probe(path):
    """Returns (width, height, pix_fmt) or None when the file will not open."""
    result = subprocess.run(
        [
            "ffprobe",
            "-v",
            "error",
            "-select_streams",
            "v",
            "-show_entries",
            "stream=width,height,pix_fmt",
            "-of",
            "csv=p=0",
            path,
        ],
        capture_output=True,
        text=True,
    )
    if result.returncode != 0 or not result.stdout.strip():
        return None
    fields = result.stdout.strip().split("\n")[0].split(",")
    if len(fields) < 3:
        return None
    try:
        return int(fields[0]), int(fields[1]), fields[2]
    except ValueError:
        return None


def raw_plane(path, name):
    """One decoded plane at its native resolution, with no scaling applied."""
    result = subprocess.run(
        [
            "ffmpeg",
            "-v",
            "error",
            "-i",
            path,
            "-vf",
            f"extractplanes={name}",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "gray",
            "-",
        ],
        capture_output=True,
    )
    return result.stdout if result.returncode == 0 and result.stdout else None


def raw_rgba(path):
    result = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", path, "-f", "rawvideo", "-pix_fmt", "rgba", "-"], capture_output=True
    )
    return result.stdout if result.returncode == 0 and result.stdout else None


def frame_hashes(path):
    """Per-frame checksums of the video track, or None when it will not decode.

    `-c copy` never re-encodes, so a correctly trimmed result must reproduce the original
    frames exactly. Comparing checksums tests that, which counting frames would not.
    """
    result = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", path, "-an", "-f", "framemd5", "-"], capture_output=True, text=True
    )
    if result.returncode != 0:
        return None, result.stderr
    hashes = [
        line.rsplit(",", 1)[-1].strip() for line in result.stdout.splitlines() if line and not line.startswith("#")
    ]
    return hashes, result.stderr


def compare_video(original_path, repaired_path):
    """Returns (frames, reference_frames, differing_frames) or None when it will not decode.

    Differences confined to the trailing boundary window are not counted; see
    EDGE_TOLERANCE_FRAMES. Anything earlier is content that changed and is counted in full.
    """
    reference, _ = frame_hashes(original_path)
    result, stderr = frame_hashes(repaired_path)
    if reference is None or result is None:
        return None

    differing = [index for index, (a, b) in enumerate(zip(reference, result)) if a != b]
    boundary = max(len(result) - EDGE_TOLERANCE_FRAMES, 0)
    counted = sum(1 for index in differing if index < boundary)

    # Decoder complaints mean the frames produced are concealment rather than content.
    if stderr.strip():
        counted = max(counted, 1)
    return len(result), len(reference), counted


class Image:
    """Decoded planes plus the geometry needed to walk them row by row."""

    def __init__(self, width, height, planes):
        self.width = width
        self.height = height
        # Each entry is (bytes, rows, stride).
        self.planes = planes

    @staticmethod
    def load(path):
        info = probe(path)
        if info is None:
            return None
        width, height, pix_fmt = info

        if os.path.splitext(path)[1].lower() not in JPEG_EXTENSIONS:
            pixels = raw_rgba(path)
            if pixels is None:
                return None
            return Image(width, height, [(pixels, height, width * 4)])

        sub_x, sub_y = SUBSAMPLING.get(pix_fmt, (1, 1))
        planes = []
        for name, (sx, sy) in (("y", (1, 1)), ("u", (sub_x, sub_y)), ("v", (sub_x, sub_y))):
            data = raw_plane(path, name)
            if data is None:
                return None
            planes.append((data, math.ceil(height / sy), math.ceil(width / sx)))
        return Image(width, height, planes)


def differing_rows(reference, result):
    """Worst per-plane count of rows whose bytes changed, over the rows both images have."""
    if len(reference.planes) != len(result.planes) or reference.width != result.width:
        return max(result.height, 1)

    worst = 0
    for (ref_bytes, ref_rows, ref_stride), (res_bytes, res_rows, res_stride) in zip(reference.planes, result.planes):
        if ref_stride != res_stride or res_stride == 0:
            return max(result.height, 1)
        scale = result.height / max(res_rows, 1)
        worst = max(
            worst,
            round(
                scale
                * sum(
                    1
                    for row in range(min(ref_rows, res_rows))
                    if ref_bytes[row * ref_stride : (row + 1) * ref_stride]
                    != res_bytes[row * res_stride : (row + 1) * res_stride]
                )
            ),
        )
    return worst


def run(command):
    result = subprocess.run(command, capture_output=True, text=True)
    return result.returncode, result.stdout + result.stderr


def build_corpus(binary, originals, corpus_dir, seed):
    shutil.rmtree(corpus_dir, ignore_errors=True)
    os.makedirs(corpus_dir, exist_ok=True)
    code, output = run([binary, "corrupt", *originals, "-o", corpus_dir, "--seed", str(seed)])
    if code != 0:
        print(output)
        sys.exit(f"generating the corpus failed with exit code {code}")
    print(output.strip())


def repair(binary, corpus_dir, out_dir, mode, references):
    shutil.rmtree(out_dir, ignore_errors=True)
    os.makedirs(out_dir, exist_ok=True)
    command = [binary, corpus_dir, "-o", out_dir, "--force", "--mode", mode]
    for reference in references:
        command += ["--reference", reference]
    # Exit code 1 or 2 just means some file was only partly recoverable, which is expected.
    _, output = run(command)
    return output


def original_for(repaired_name, originals):
    stem = repaired_name.split("__")[0]
    for path in originals:
        if os.path.splitext(os.path.basename(path))[0] == stem:
            return path
    return None


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", default="target/release/file_fixer")
    parser.add_argument("--corpus", default="tmp/corpus")
    parser.add_argument("--out", default="tmp/out")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--modes", nargs="+", default=["balanced", "aggressive"])
    # Healthy files of the same provenance. Header damage destroys the decoder tables, and only
    # another file from the same source can supply them back.
    parser.add_argument("--reference", nargs="*", default=[])
    parser.add_argument("originals", nargs="+")
    args = parser.parse_args()

    missing = [path for path in args.originals if not os.path.isfile(path)]
    if missing:
        sys.exit(f"missing input files: {', '.join(missing)}")

    build_corpus(args.binary, args.originals, args.corpus, args.seed)
    references = {path: Image.load(path) for path in args.originals}
    failures = []

    for mode in args.modes:
        out_dir = f"{args.out}_{mode}"
        print(f"\n=== repair, mode {mode} ===")
        print(repair(args.binary, args.corpus, out_dir, mode, args.reference).strip())

        print(f"\n{'file':44} {'rows':>10} {'recovered':>10}  content matches original")
        print("-" * 92)
        for name in sorted(os.listdir(out_dir)):
            original = original_for(name, args.originals)
            if original is None:
                continue
            reference = references.get(original)
            if reference is None and os.path.splitext(name)[1].lower() not in VIDEO_EXTENSIONS:
                continue

            label = re.sub(r"_seed\d+\.fixedffile\..*$", "", name)[:44]
            path = os.path.join(out_dir, name)

            if os.path.splitext(name)[1].lower() in VIDEO_EXTENSIONS:
                outcome = compare_video(original, path)
                unit = "frames"
            else:
                result = Image.load(path)
                outcome = (
                    None
                    if result is None or reference is None
                    else (result.height, reference.height, differing_rows(reference, result))
                )
                unit = "rows"

            if outcome is None:
                failures.append(f"{mode}/{name}: result does not decode")
                print(f"{label:44} {'-':>10} {'-':>10}  DOES NOT DECODE")
                continue

            recovered, total, differing = outcome
            share = recovered / max(total, 1) * 100
            verdict = "yes" if differing == 0 else f"NO ({differing} {unit} differ)"
            print(f"{label:44} {recovered:>4}/{total:<5} {share:9.1f}%  {verdict}")
            if differing and mode in LOSSLESS_MODES:
                failures.append(f"{mode}/{name}: {differing} {unit} differ from the original")

    print()
    if failures:
        for failure in failures:
            print(f"FAIL {failure}")
        sys.exit(1)
    print("OK: every lossless-mode result contains only original content")


if __name__ == "__main__":
    main()
