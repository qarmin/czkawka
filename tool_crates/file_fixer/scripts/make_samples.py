#!/usr/bin/env python3
"""Builds one healthy sample file per supported format, for damaging and repairing.

Everything is synthesized rather than copied from somewhere: ffmpeg draws the source material
(a test pattern and a tone), and the two formats ffmpeg does not write - ZIP and PDF - are
assembled here. That keeps the corpus reproducible on any machine and keeps the repository free
of binary fixtures.

The samples are deliberately of a realistic size, a hundred kilobytes or so. The damage classes
in the corpus zero four kilobytes at a time, and against a two-kilobyte file that is not a
damaged file, it is a deleted one.

Usage: make_samples.py [OUTPUT_DIR]   (default tmp/samples)
"""

import os
import shutil
import struct
import subprocess
import sys
import zlib

# Long enough that a truncation leaves something to recover, short enough to repair quickly.
VIDEO_SECONDS = 4
AUDIO_SECONDS = 5
VIDEO_SIZE = "320x240"
FRAME_RATE = 15

PATTERN = f"testsrc2=size={VIDEO_SIZE}:rate={FRAME_RATE}"
# Stills are drawn larger than the video: a still of a few kilobytes would be wiped out
# entirely by the corpus's four-kilobyte hole rather than damaged by it.
STILL_PATTERN = "testsrc2=size=640x480"
TONE = "sine=frequency=440:sample_rate=44100"


def have(binary):
    return shutil.which(binary) is not None


def ffmpeg(args, target):
    """Runs ffmpeg, returning True when the target was produced."""
    result = subprocess.run(["ffmpeg", "-v", "error", "-y", *args, target], capture_output=True, text=True)
    if result.returncode != 0:
        print(f"  ! {os.path.basename(target)}: {result.stderr.strip().splitlines()[-1:] or ['failed']}")
        return False
    return True


def build_media(out):
    """The formats ffmpeg can write directly."""
    made = []

    video = ["-f", "lavfi", "-i", PATTERN, "-t", str(VIDEO_SECONDS)]
    audio = ["-f", "lavfi", "-i", TONE, "-t", str(AUDIO_SECONDS)]
    still = ["-f", "lavfi", "-i", STILL_PATTERN, "-frames:v", "1"]

    targets = [
        # An MP4 with its index at the front: truncating one with the index at the end
        # destroys it outright, which tests nothing about recovery.
        ("clip.mp4", video + ["-c:v", "libx264", "-pix_fmt", "yuv420p", "-movflags", "+faststart"]),
        # The same recording in HEVC, with its index at the *end*: the scanner reads a second
        # codec now, and only a file whose index a truncation destroys exercises the rebuild.
        (
            "clip_hevc.mp4",
            video + ["-c:v", "libx265", "-pix_fmt", "yuv420p", "-x265-params", "log-level=error", "-tag:v", "hvc1"],
        ),
        # Fragmented: no sample tables at all, the timing carried per fragment instead.
        (
            "clip_frag.mp4",
            video
            + [
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+frag_keyframe+empty_moov",
                "-frag_duration",
                "500000",
            ],
        ),
        ("clip.avi", video + ["-c:v", "mpeg4"]),
        ("clip.mkv", video + ["-c:v", "libx264", "-pix_fmt", "yuv420p"]),
        # A program stream, with audio: the packet chain a real .mpg carve is made of only
        # exists once there is more than one stream to interleave.
        ("clip.mpg", video + audio + ["-c:v", "mpeg2video", "-c:a", "mp2", "-f", "vob"]),
        ("clip.gif", video + ["-vf", "fps=8,scale=160:-1"]),
        ("clip.webp", video + ["-vf", "fps=8,scale=160:-1", "-loop", "0"]),
        ("tone.wav", audio + ["-c:a", "pcm_s16le"]),
        ("tone.flac", audio + ["-c:a", "flac"]),
        ("still.png", still),
        ("still.jpg", still + ["-q:v", "3"]),
        ("still.bmp", still),
        ("still.tif", still),
        ("still.webp", still + ["-quality", "90"]),
        ("still.gif", still),
    ]

    for name, args in targets:
        if ffmpeg(args, os.path.join(out, name)):
            made.append(name)
    return made


def build_zip(out, members):
    """A ZIP holding the samples already made, so its members are real files."""
    import zipfile

    target = os.path.join(out, "archive.zip")
    with zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED) as archive:
        for name in members:
            archive.write(os.path.join(out, name), arcname=name)
        # One stored member as well: the repair path treats stored and deflated data
        # differently when salvaging a partial one.
        archive.writestr(
            zipfile.ZipInfo("notes.txt"),
            "a stored member, so the archive exercises both compression methods\n" * 200,
            compress_type=zipfile.ZIP_STORED,
        )
    return ["archive.zip"]


def jpeg_size(data):
    """Width and height from a JPEG's frame header."""
    offset = 2
    while offset + 9 < len(data):
        if data[offset] != 0xFF:
            offset += 1
            continue
        marker = data[offset + 1]
        length = struct.unpack(">H", data[offset + 2 : offset + 4])[0]
        if 0xC0 <= marker <= 0xCF and marker not in (0xC4, 0xC8, 0xCC):
            height, width = struct.unpack(">HH", data[offset + 5 : offset + 9])
            return width, height
        offset += 2 + length
    return 612, 792


def build_pdf(out):
    """A PDF with a page whose content is the sample JPEG, embedded as-is.

    Written by hand rather than by a converter so the file has the shape the repairs care
    about: a handful of numbered objects, one of them a stream, and a cross-reference table
    that has to agree with where they landed.
    """
    jpeg_path = os.path.join(out, "still.jpg")
    if not os.path.exists(jpeg_path):
        return []
    image = open(jpeg_path, "rb").read()
    width, height = jpeg_size(image)

    # Repeated text, compressed, so the document has a second stream worth recovering.
    text = b"BT /F1 18 Tf 40 750 Td (file_fixer sample document) Tj ET\n"
    text += b"".join(
        f"BT /F1 9 Tf 40 {720 - line * 11} Td (line {line}: the quick brown fox jumps over the lazy dog) Tj ET\n".encode()
        for line in range(60)
    )
    content = zlib.compress(text)

    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R "
        b"/Resources << /XObject << /Im0 5 0 R >> /Font << /F1 6 0 R >> >> >>",
        b"<< /Length " + str(len(content)).encode() + b" /Filter /FlateDecode >>\nstream\n" + content + b"\nendstream",
        b"<< /Type /XObject /Subtype /Image /Width "
        + str(width).encode()
        + b" /Height "
        + str(height).encode()
        + b" /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length "
        + str(len(image)).encode()
        + b" >>\nstream\n"
        + image
        + b"\nendstream",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ]

    out_bytes = bytearray(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")
    offsets = []
    for number, body in enumerate(objects, start=1):
        offsets.append(len(out_bytes))
        out_bytes += f"{number} 0 obj\n".encode() + body + b"\nendobj\n"

    xref_at = len(out_bytes)
    out_bytes += f"xref\n0 {len(objects) + 1}\n".encode()
    out_bytes += b"0000000000 65535 f \n"
    for offset in offsets:
        out_bytes += f"{offset:010} 00000 n \n".encode()
    out_bytes += f"trailer\n<< /Size {len(objects) + 1} /Root 1 0 R >>\n".encode()
    out_bytes += f"startxref\n{xref_at}\n%%EOF\n".encode()

    with open(os.path.join(out, "document.pdf"), "wb") as target:
        target.write(out_bytes)
    return ["document.pdf"]


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "tmp/samples"
    os.makedirs(out, exist_ok=True)

    if not have("ffmpeg"):
        print("ffmpeg is not installed: only the ZIP and PDF samples can be built")
        made = []
    else:
        made = build_media(out)

    # The archive holds whatever was produced, which keeps it useful even on a machine
    # without ffmpeg - it just holds less.
    members = [name for name in made if name.startswith("still")] or []
    made += build_zip(out, members)
    made += build_pdf(out)

    print(f"{len(made)} sample(s) in {out}:")
    for name in sorted(made):
        size = os.path.getsize(os.path.join(out, name))
        print(f"  {name:16} {size / 1024:8.1f} KB")
    return 0 if made else 1


if __name__ == "__main__":
    sys.exit(main())
