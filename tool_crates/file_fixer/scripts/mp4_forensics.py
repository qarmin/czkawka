#!/usr/bin/env python3
"""Inspect and rebuild MP4 files whose container structure no longer parses.

The repairer works through ffmpeg, which refuses a file the moment `moov` is missing and
tells you nothing else. This script looks at the bytes directly, so a file ffmpeg calls
"moov atom not found" can still be taken apart and understood.

The case it was written for is a carved file: a recovery tool found the media data but wrote
`ftyp` followed by one `mdat` claiming the rest of the file, which swallows the real `moov`
sitting behind it. Nothing is lost - the index is right there, just not where a parser looks.

Four subcommands, cheapest first:

  boxes     walk the top level and show where the structure stops making sense
  moov      find every `moov` in the file, wherever it is buried, and summarize its tracks
  relink    rebuild playable files from those indexes, without moving a byte of media data
  findbase  locate where a track's samples really live, when the index offsets are shifted

`relink` only ever rewrites box headers and chunk offsets. Sample data is copied verbatim,
so a file it produces contains original content or nothing.
"""

import argparse
import os
import re
import struct
import subprocess
import sys

# A box type is four printable characters; anything else means the walk has left the structure.
BOX_TYPE = re.compile(rb"[ -~]{4}")
CONTAINER_BOXES = {b"moov", b"trak", b"mdia", b"minf", b"stbl", b"edts", b"udta"}
# H.264 NAL types that appear in stored samples. 0 and 24+ do not.
VALID_NAL_TYPES = range(1, 24)
# Types a coded picture can start with: slices, SEI, parameter sets, access unit delimiter.
PICTURE_NAL_TYPES = frozenset({1, 5, 6, 7, 8, 9})
# No single NAL unit in a consumer recording comes near this; a longer one means the four
# bytes read as its length were not a length at all.
MAX_NAL_UNIT = 4 << 20


def read_file(path):
    with open(path, "rb") as handle:
        return handle.read()


def iter_boxes(data, start, end):
    """Yield (type, box_start, body_start, box_end) for one level of the tree."""
    offset = start
    while offset + 8 <= end:
        size = struct.unpack(">I", data[offset : offset + 4])[0]
        box_type = data[offset + 4 : offset + 8]
        header = 8
        if size == 1:
            if offset + 16 > end:
                return
            size = struct.unpack(">Q", data[offset + 8 : offset + 16])[0]
            header = 16
        elif size == 0:
            size = end - offset
        if size < header or offset + size > end or not BOX_TYPE.fullmatch(box_type):
            return
        yield box_type, offset, offset + header, offset + size
        offset += size


def find_box(data, start, end, wanted, recurse_into=CONTAINER_BOXES):
    for box_type, _, body, box_end in iter_boxes(data, start, end):
        if box_type == wanted:
            return body, box_end
        if box_type in recurse_into:
            found = find_box(data, body, box_end, wanted, recurse_into)
            if found:
                return found
    return None


def collect_boxes(data, start, end, wanted, out=None):
    out = {} if out is None else out
    for box_type, _, body, box_end in iter_boxes(data, start, end):
        if box_type in wanted:
            out.setdefault(box_type, []).append((body, box_end))
        if box_type in CONTAINER_BOXES:
            collect_boxes(data, body, box_end, wanted, out)
    return out


# --------------------------------------------------------------------------- moov discovery


def find_moovs(data):
    """Every plausible `moov`, including ones buried inside an oversized `mdat`.

    A four-byte type tag alone is far too weak a signal in megabytes of compressed video, so a
    hit only counts when the length field in front of it fits the file and `mvhd` follows -
    `moov` is required to start with it.
    """
    total = len(data)
    found = []
    for match in re.finditer(b"moov", data):
        start = match.start() - 4
        if start < 0:
            continue
        size = struct.unpack(">I", data[start : start + 4])[0]
        if not 16 <= size <= total - start:
            continue
        if data[start + 12 : start + 16] != b"mvhd":
            continue
        found.append((start, size))
    return found


# --------------------------------------------------------------------------- sample tables


class Track:
    """The sample tables of one track, flattened into something addressable."""

    def __init__(self, data, stbl_start, stbl_end):
        tables = {}
        for box_type, _, body, box_end in iter_boxes(data, stbl_start, stbl_end):
            tables[box_type] = (body, box_end)
        self.ok = False
        if b"stsz" not in tables or b"stsc" not in tables:
            return

        body, _ = tables[b"stsz"]
        uniform = struct.unpack(">I", data[body + 4 : body + 8])[0]
        count = struct.unpack(">I", data[body + 8 : body + 12])[0]
        if uniform:
            self.sizes = [uniform] * count
        else:
            raw = data[body + 12 : body + 12 + count * 4]
            self.sizes = list(struct.unpack(f">{len(raw) // 4}I", raw[: len(raw) // 4 * 4]))

        body, _ = tables[b"stsc"]
        entries = struct.unpack(">I", data[body + 4 : body + 8])[0]
        self.stsc = [struct.unpack(">III", data[body + 8 + i * 12 : body + 20 + i * 12]) for i in range(entries)]

        key = b"stco" if b"stco" in tables else b"co64"
        if key not in tables:
            return
        body, _ = tables[key]
        chunks = struct.unpack(">I", data[body + 4 : body + 8])[0]
        self.width, self.fmt = (4, ">I") if key == b"stco" else (8, ">Q")
        self.entries_at = body + 8
        self.offsets = [
            struct.unpack(self.fmt, data[body + 8 + i * self.width : body + 8 + (i + 1) * self.width])[0]
            for i in range(chunks)
        ]

        self.codec = self._codec(data, tables)
        self.ok = bool(self.offsets) and bool(self.sizes)

    @staticmethod
    def _codec(data, tables):
        if b"stsd" not in tables:
            return b"????"
        body, end = tables[b"stsd"]
        for box_type, _, _, _ in iter_boxes(data, body + 8, end):
            return box_type
        return b"????"

    def samples_in_chunk(self, index):
        per_chunk = 1
        for first, count, _ in self.stsc:
            if index + 1 >= first:
                per_chunk = count
            else:
                break
        return per_chunk

    def chunk_spans(self):
        """(chunk_offset, byte_length, first_sample_index) for every chunk."""
        sample = 0
        for index, offset in enumerate(self.offsets):
            count = self.samples_in_chunk(index)
            length = sum(self.sizes[sample : sample + count])
            yield offset, length, sample
            sample += count

    def media_end(self):
        return max((offset + length for offset, length, _ in self.chunk_spans()), default=0)

    def media_start(self):
        return min(self.offsets, default=0)


def tracks_of(data, moov_start, moov_size):
    found = []
    for box_type, _, body, box_end in iter_boxes(data, moov_start + 8, moov_start + moov_size):
        if box_type != b"trak":
            continue
        stbl = find_box(data, body, box_end, b"stbl")
        if not stbl:
            continue
        track = Track(data, *stbl)
        if track.ok:
            found.append(track)
    return found


# --------------------------------------------------------------------------- NAL fingerprint


def nal_chain_fits(data, position, sizes):
    """True when length-prefixed NAL units tile `sizes` exactly, starting at `position`.

    This is the test that says "the samples really are here". A sample in an MP4 is a run of
    NAL units, each introduced by its own big-endian length, and the run has to land on the
    sample boundary the index declares - to the byte. Random data survives one such check now
    and then; it does not survive several in a row.
    """
    total = len(data)
    for size in sizes:
        consumed = 0
        while consumed < size:
            head = position + consumed
            if head + 5 > total:
                return False
            length = struct.unpack(">I", data[head : head + 4])[0]
            header = data[head + 4]
            if length == 0 or header & 0x80 or (header & 0x1F) not in VALID_NAL_TYPES:
                return False
            consumed += 4 + length
        if consumed != size:
            return False
        position += size
    return True


def walk_nal_chain(data, position, max_unit=MAX_NAL_UNIT):
    """Follow length-prefixed NAL units from `position` until they stop making sense.

    Returns (units, end). A chunk of video ends where the interleaved audio chunk begins, so
    the walk stopping is normal rather than a sign of damage.

    `max_unit` matters as much as the type check: four bytes of arbitrary data read as a
    length happily claim a megabyte, and a single such unit would otherwise look like a long,
    healthy chain.
    """
    total = len(data)
    units = []
    while position + 5 <= total:
        length = struct.unpack(">I", data[position : position + 4])[0]
        header = data[position + 4]
        if not 0 < length <= max_unit or position + 4 + length > total:
            break
        if header & 0x80 or (header & 0x1F) not in VALID_NAL_TYPES:
            break
        units.append((position + 4, length))
        position += 4 + length
    return units, position


def next_chain(data, position, min_bytes=64 * 1024, min_units=4):
    """The next place a real video chunk starts, skipping over interleaved audio.

    Three conditions together are what keep audio from being mistaken for video: the chain has
    to open on a picture NAL, run for several units, and cover a substantial number of bytes.
    Any one of them alone fires on compressed audio often enough to be useless.
    """
    prefilter = re.compile(rb"\x00[\x00-\x0f]")
    for match in prefilter.finditer(data, position):
        start = match.start()
        if data[start + 4] & 0x1F not in PICTURE_NAL_TYPES:
            continue
        units, end = walk_nal_chain(data, start)
        if len(units) >= min_units and end - start >= min_bytes:
            return start, units, end
    return None


def find_base(data, sizes, probes=4, limit=None):
    """Offsets where a run of samples with these sizes actually starts.

    The regex prefilter is what makes this tractable in Python: the first length prefix cannot
    exceed the sample size, which pins its top bytes, and the C-level scan throws away
    almost every position before any Python code runs.
    """
    sizes = sizes[:probes]
    if not sizes:
        return []
    ceiling = sizes[0]
    if ceiling >= 1 << 24:
        prefilter = re.compile(rb"[\x00-\xff]")
    else:
        prefilter = re.compile(b"\x00[\x00-" + bytes([min(255, ceiling >> 16)]) + b"]")

    hits = []
    for match in prefilter.finditer(data):
        if nal_chain_fits(data, match.start(), sizes):
            hits.append(match.start())
            if limit and len(hits) >= limit:
                break
    return hits


# --------------------------------------------------------------------------- rebuilding


def write_box_header(buffer, at, size, box_type):
    struct.pack_into(">I", buffer, at, size)
    buffer[at + 4 : at + 8] = box_type


def enclosing_box(data, target):
    """Start of the top-level box that swallowed `target`, or None if nothing did.

    The header to shorten is not at a fixed address: `ftyp` is 24 bytes in some files and 32
    in others, and writing over a guessed offset silently corrupts a healthy file.
    """
    for _, start, _, end in iter_boxes(data, 0, len(data)):
        if start == target:
            return None
        if start < target < end:
            return start
    return None


def relink(data, moov_start, moov_size, out_path, shift=0):
    """Rebuild a parseable file around an index that is already in the right place.

    Media data never moves, so the absolute chunk offsets the index stores stay true. Only
    box headers are rewritten, plus the chunk offsets themselves when `shift` is non-zero.
    """
    total = len(data)
    buffer = bytearray(data)
    tracks = tracks_of(data, moov_start, moov_size)
    if not tracks:
        return None

    if shift:
        for track in tracks:
            for index, offset in enumerate(track.offsets):
                moved = offset + shift
                if moved < 0 or (track.width == 4 and moved > 0xFFFFFFFF):
                    return None
                struct.pack_into(track.fmt, buffer, track.entries_at + index * track.width, moved)

    swallowed_by = enclosing_box(data, moov_start)
    if swallowed_by is not None:
        write_box_header(buffer, swallowed_by, moov_start - swallowed_by, b"mdat")

    # A demuxer takes the first index it meets, so any other one still sitting at the top
    # level would quietly win and make this candidate identical to the previous. Retyping is
    # confined to boxes the walk actually reaches, which is what keeps it from writing over
    # the four bytes of media data that a buried `moov` is really made of.
    for box_type, start, _, _ in iter_boxes(buffer, 0, len(buffer)):
        if box_type == b"moov" and start != moov_start:
            buffer[start + 4 : start + 8] = b"free"

    end = moov_start + moov_size
    furthest = max(track.media_end() for track in tracks) + shift
    if furthest > end and end + 8 <= total:
        write_box_header(buffer, end, total - end, b"mdat")
        end = total

    with open(out_path, "wb") as handle:
        handle.write(buffer[:end])
    return end


def probe_file(path):
    """What ffprobe makes of the result. Absent ffmpeg is not an error, just less information."""
    try:
        done = subprocess.run(
            [
                "ffprobe",
                "-v",
                "error",
                "-show_entries",
                "stream=codec_name,codec_type,width,height,nb_frames",
                "-show_entries",
                "format=duration",
                "-of",
                "default=nw=1",
                path,
            ],
            capture_output=True,
            text=True,
            timeout=300,
            check=False,
        )
    except (OSError, subprocess.SubprocessError):
        return "ffprobe unavailable"
    if done.returncode != 0 or done.stderr.strip():
        first = done.stderr.strip().splitlines()
        return "REJECTED: " + (first[0] if first else "unknown error")
    return " ".join(done.stdout.split())


# --------------------------------------------------------------------------- subcommands


def cmd_boxes(args):
    for path in args.files:
        data = read_file(path)
        print(f"=== {path} ({len(data):,} B)")
        walked = 0
        for box_type, start, _, end in iter_boxes(data, 0, len(data)):
            print(f"  @{start:>14,}  {box_type.decode('ascii', 'replace')}  {end - start:>14,} B")
            walked = end
        if walked < len(data):
            print(f"  !! walk stopped at {walked:,}, {len(data) - walked:,} B unaccounted for")
        print()


def cmd_moov(args):
    for path in args.files:
        data = read_file(path)
        print(f"=== {path} ({len(data):,} B)")
        moovs = find_moovs(data)
        if not moovs:
            print("  no moov found - the index is genuinely gone, a reference file is needed\n")
            continue
        for number, (start, size) in enumerate(moovs, 1):
            buried = start > 32
            where = "buried inside mdat" if buried else "at the front"
            print(f"  moov #{number} @{start:,} ({size:,} B, {where})")
            for track in tracks_of(data, start, size):
                codec = track.codec.decode("ascii", "replace")
                print(
                    f"      {codec}: {len(track.sizes):,} samples in {len(track.offsets):,} chunks, "
                    f"data {track.media_start():,}..{track.media_end():,}"
                )
            print(f"      index ends @{start + size:,}, file ends @{len(data):,}")
        print()


def cmd_relink(args):
    os.makedirs(args.out, exist_ok=True)
    for path in args.files:
        data = read_file(path)
        stem = os.path.basename(path).rsplit(".", 1)[0]
        print(f"=== {path} ({len(data):,} B)")
        for number, (start, size) in enumerate(find_moovs(data), 1):
            out_path = os.path.join(args.out, f"{stem}.moov{number}.mp4")
            written = relink(data, start, size, out_path, shift=args.shift)
            if written is None:
                print(f"  moov #{number}: unusable tables")
                continue
            print(f"  moov #{number} @{start:,} -> {out_path} ({written:,} B)")
            if not args.no_probe:
                print(f"      {probe_file(out_path)}")
        print()


def avc_parameter_sets(data):
    """SPS and PPS out of any `avcC` in the file.

    A carved blob can carry an index that belongs to a different recording, but the decoder
    configuration is generic to the encoder settings, so it is still the right one to use.
    """
    for match in re.finditer(b"avcC", data):
        start = match.start() - 4
        if start < 0:
            continue
        size = struct.unpack(">I", data[start : start + 4])[0]
        if not 16 <= size <= 4096:
            continue
        body = data[start + 8 : start + size]
        cursor = 5
        sets = []
        try:
            for mask in (0x1F, 0xFF):
                count = body[cursor] & mask
                cursor += 1
                group = []
                for _ in range(count):
                    length = struct.unpack(">H", body[cursor : cursor + 2])[0]
                    cursor += 2
                    group.append(body[cursor : cursor + length])
                    cursor += length
                sets.append(group)
        except (IndexError, struct.error):
            continue
        sps, pps = sets
        if sps and pps:
            return sps, pps
    return [], []


def cmd_carve(args):
    """Rebuild the video by following the stream itself, ignoring the index entirely.

    This is the fallback for a carved file whose `moov` describes some other recording: the
    sample tables are useless, but length-prefixed NAL units describe their own boundaries, so
    the stream can be read without them. Output is Annex-B, which ffmpeg will remux into MP4.
    """
    for path in args.files:
        data = read_file(path)
        stem = os.path.basename(path).rsplit(".", 1)[0]
        sps, pps = avc_parameter_sets(data)
        print(f"=== {path} ({len(data):,} B)")
        if not sps:
            print("  no avcC anywhere, cannot supply a decoder configuration\n")
            continue

        raw_path = os.path.join(args.out, f"{stem}.h264")
        os.makedirs(args.out, exist_ok=True)
        position, chunks, units_total = 0, 0, 0
        with open(raw_path, "wb") as handle:
            handle.writelines(b"\x00\x00\x00\x01" + parameter_set for parameter_set in sps + pps)
            while True:
                found = next_chain(data, position, args.min_chunk)
                if not found:
                    break
                start, units, end = found
                handle.writelines(b"\x00\x00\x00\x01" + data[offset : offset + length] for offset, length in units)
                chunks += 1
                units_total += len(units)
                print(f"  chunk {chunks:>3}: {len(units):>5} NAL units, {start:>12,}..{end:,}")
                position = end

        print(f"  {chunks} video chunk(s), {units_total:,} NAL units -> {raw_path}")
        if args.no_probe:
            print()
            continue
        mp4_path = os.path.join(args.out, f"{stem}.carved.mp4")
        subprocess.run(
            ["ffmpeg", "-y", "-v", "error", "-r", str(args.fps), "-i", raw_path, "-c", "copy", mp4_path],
            check=False,
            capture_output=True,
        )
        print(f"  {mp4_path}: {probe_file(mp4_path)}\n")


def cmd_findbase(args):
    data = read_file(args.file)
    moovs = find_moovs(data)
    if not moovs:
        print("no moov, nothing to align against")
        return 1
    index = args.moov - 1
    if not 0 <= index < len(moovs):
        print(f"file has {len(moovs)} moov(s)")
        return 1
    start, size = moovs[index]

    for track in tracks_of(data, start, size):
        codec = track.codec.decode("ascii", "replace")
        if not codec.startswith("avc"):
            print(f"{codec}: skipped, the fingerprint only understands H.264")
            continue
        spans = list(track.chunk_spans())
        chunk_offset, _, first_sample = spans[0]
        sizes = track.sizes[first_sample : first_sample + args.probes]
        print(f"{codec}: index says chunk 0 is at {chunk_offset:,}; sample sizes {sizes}")
        hits = find_base(data, sizes, probes=args.probes, limit=args.limit)
        if not hits:
            print("  no position in the file carries this run of samples")
            continue
        for hit in hits:
            print(f"  found at {hit:,}  -> shift {hit - chunk_offset:+,}")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)

    boxes = sub.add_parser("boxes", help="walk the top-level box structure")
    boxes.add_argument("files", nargs="+")
    boxes.set_defaults(func=cmd_boxes)

    moov = sub.add_parser("moov", help="find every index in the file, buried or not")
    moov.add_argument("files", nargs="+")
    moov.set_defaults(func=cmd_moov)

    rebuild = sub.add_parser("relink", help="rebuild playable files around a buried index")
    rebuild.add_argument("files", nargs="+")
    rebuild.add_argument("--out", required=True, help="directory for the rebuilt files")
    rebuild.add_argument("--shift", type=int, default=0, help="add this to every chunk offset")
    rebuild.add_argument("--no-probe", action="store_true", help="skip the ffprobe check")
    rebuild.set_defaults(func=cmd_relink)

    carve = sub.add_parser("carve", help="rebuild the video from the stream, ignoring the index")
    carve.add_argument("files", nargs="+")
    carve.add_argument("--out", required=True, help="directory for the rebuilt files")
    carve.add_argument("--fps", type=float, default=30.0, help="frame rate to assume, the index is gone")
    carve.add_argument("--min-chunk", type=int, default=64 * 1024, help="smallest run of NAL units to trust")
    carve.add_argument("--no-probe", action="store_true", help="skip the remux and ffprobe check")
    carve.set_defaults(func=cmd_carve)

    base = sub.add_parser("findbase", help="locate where the samples really are")
    base.add_argument("file")
    base.add_argument("--moov", type=int, default=1, help="which index to align (1-based)")
    base.add_argument("--probes", type=int, default=4, help="consecutive samples that must match")
    base.add_argument("--limit", type=int, default=8, help="stop after this many hits")
    base.set_defaults(func=cmd_findbase)

    args = parser.parse_args()
    return args.func(args) or 0


if __name__ == "__main__":
    sys.exit(main())
