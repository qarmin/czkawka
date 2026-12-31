# Development scripts

Checks and forensics that are too slow, too interactive, or too dependent on external tools to
live in the Rust test suite. None of them are needed to build or use `file_fixer`.

## `make_samples.py`

Builds one healthy sample per supported format in `tmp/samples`, which the corpus, the
snapshot and several Rust tests all work from. Everything is synthesized - ffmpeg (dev only) draws a test
pattern and a tone, and the ZIP and PDF are assembled by the script - so the samples are
reproducible anywhere and the repository carries no binary fixtures. Tests that need a sample
skip themselves when it is absent, so run this before trusting a green test run.

```
python3 scripts/make_samples.py            # into tmp/samples
just samples                               # the same, plus the extras derived from local files
```

## `recovery_matrix.py`

Damages every sample every way, repairs the lot in each mode, and writes
`metrics/recovery.md`: how much of each file came back, in that format's own unit. The point is
a number that can be diffed - a strategy that quietly stops finding half the frames still
passes every assertion about not inventing content, and only a committed snapshot makes that
visible in review.

```
just matrix                                # refresh the committed table
python3 scripts/recovery_matrix.py --modes balanced --out /tmp/one.md
```

## `verify_recovery.py`

End-to-end proof that a repaired file contains original content and nothing else. Builds a
damaged corpus from healthy inputs, repairs it, then decodes original and result with ffmpeg -
an implementation sharing no code with the repairer - and compares raw Y/U/V planes. Exits
non-zero when a lossless-mode result contains content the original did not have.

```
python3 scripts/verify_recovery.py --input tmp/healthy --work tmp/verify
```

## `check_real_files.py`

Runs the repairer over a real collection and checks it does not libel the healthy files: a
file ffmpeg accepts must not come back `unrecoverable`. The synthetic corpus only proves the
tool can undo damage it created itself; this proves its idea of a format survives contact with
files it did not make.

```
python3 scripts/check_real_files.py /home/user/Pictures --recursive
```

## `mp4_forensics.py`

Takes apart an MP4 that no longer parses, for the case where ffmpeg says `moov atom not found`
and stops. Reads the bytes directly and prints what it finds.

`file_fixer` now performs both of these repairs itself - `mp4_relink` frees a buried index and
`mp4_rebuild_index` reads the stream when no index fits - so this script is a **diagnostic**
rather than the way to fix a file. Reach for it to find out *why* a particular file came back
`unrecoverable`, or to check what an index actually claims before believing it.

```
python3 scripts/mp4_forensics.py boxes    broken.mp4          # top-level structure
python3 scripts/mp4_forensics.py moov     broken.mp4          # find indexes, buried or not
python3 scripts/mp4_forensics.py relink   broken.mp4 --out recovered/
python3 scripts/mp4_forensics.py findbase broken.mp4          # are the samples where the index says?
python3 scripts/mp4_forensics.py carve    broken.mp4 --out recovered/
```

The subcommands form a diagnostic ladder, and the right one depends on what `moov` reports:

| `moov` says | meaning | what to run |
| --- | --- | --- |
| nothing found | the index is genuinely gone | nothing here helps; a reference file is needed |
| found, `findbase` confirms the offsets | only the `mdat` length is wrong | `relink` |
| found, `findbase` finds the samples elsewhere | data shifted by a constant | `relink --shift N` |
| found, `findbase` finds nothing | the index belongs to a *different* recording | `carve` |

That last row is the common one for files produced by a carving recovery tool, which writes
`ftyp` plus one `mdat` claiming the rest of the file and can glue the tail of one recording to
the body of another. `carve` ignores the index entirely and follows the H.264 stream instead:
length-prefixed NAL units describe their own boundaries, so the video can be read without any
sample table, resynchronizing across the interleaved audio chunks. The decoder configuration
comes from any `avcC` in the file, which stays valid because it describes the encoder settings
rather than the particular recording.

`carve` recovers video only, and the frame rate is a guess (`--fps`) because the timing lived
in the index. `relink` is the better outcome wherever it applies: it rewrites box headers
only, never moves a byte of media data, and keeps audio and timing intact.

The script's `carve` takes the decoder configuration from the file it is carving, so it cannot
help a file with no `avcC` anywhere - about half of a carved collection. `file_fixer` covers
those by learning configurations from the rest of the batch first; see `--learn-from`.
