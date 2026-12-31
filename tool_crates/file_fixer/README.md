# file_fixer

Repairs damaged media files, recovering as much content as the data allows.

The core is not a fixed repair pipeline but a search: each format proposes a set of
strategies, every strategy produces a candidate output, candidates are scored, and the best
one wins. "Repair" is genuinely ambiguous for a damaged file - cutting at the last verifiable
point and resynchronizing past the damage are both defensible, and which is better depends on
the file.

## Status

Fourteen formats, all with real repair strategies.

| Format | What it repairs |
|---|---|
| PNG | partial row recovery, checksum-verified truncation, decoding past damage, header reconstruction from the row stride. Animated PNG (`acTL`) is recognized and honestly declined - the poster frame is not enough to call it a repair |
| JPEG | entropy-stream scanner, lossless canvas crop, desynchronization detection, header from a reference. Progressive and lossless variants are recognized and declined |
| MP4 | tolerant remux, trim to the last cleanly decoding frame, an index freed from an oversized `mdat` or corrected when every offset in it is shifted, a cut at the last whole fragment for fragmented recordings, and a full rebuild by scanning the media for frames when no index survives - H.264, HEVC, Motion JPEG or MPEG-4 Part 2. MOV, M4V, 3GP, HEIC and HEIF ride on the same ISO-BMFF strategies |
| AVI | tolerant remux, trim, and a container rebuilt around the surviving chunk chain when the RIFF header and index are destroyed outright - the frames are copied byte for byte and re-indexed, with `--reference` supplying the frame rate nothing in the data records |
| MKV/WebM | cut at the last complete cluster with the Segment length corrected in place (byte-faithful), tolerant remux, trim, and a rebuilt EBML header when the declaration is gone |
| GIF | per-frame pixel-count verification, trailer repair, truncation to the last whole frame, salvage of a partly decoded frame, header and palette reconstruction |
| BMP | header correction, truncation to complete rows, and geometry recovered from the pixels themselves when the header is destroyed |
| WAV | length fields corrected (the classic interrupted-recorder case, repaired in safe mode), truncation to whole sample frames, header rebuilt from a surviving `fmt ` chunk or a reference |
| FLAC | per-frame CRC verification, truncation to the verified prefix, resynchronization past damage, and an exact header rebuild from the frames themselves |
| WebP | outer length correction, truncation to whole chunks (an animation keeps its frames), header rebuilt around a surviving image chunk |
| TIFF | directory rewriting, truncation to whole strips, a directory found by scanning when the header is gone, and geometry from a reference when the directory itself was lost. Tiled images and BigTIFF are declined |
| ZIP | central directory rebuilt from the local headers with every member CRC-verified (safe mode), broken members dropped, and the readable part of a half-written member salvaged under a `.partial` name |
| PDF | cross-reference table rebuilt from the objects, including objects packed inside compressed object streams; truncation to the last complete object; catalog and header reconstruction |
| MPEG-PS | the pack chain walked to the last whole packet and cut there, plus a carve's mid-sector start dropped - both exact. Tolerant remux and trim as well, though on a real corpus they rarely win: the damage in these carves is macroblock damage inside otherwise intact pictures, which no container repair reaches, so the file as recorded competes as a candidate and usually wins. VOB, MOD and raw `.m2v` ride along |

[metrics/recovery.md](metrics/recovery.md) is a committed snapshot of how much each format
recovers from each damage class in each mode, regenerated with `just matrix`.

## Usage

```sh
file_fixer photo.png                          # repair one file
file_fixer -r ~/Pictures -o /tmp/fixed        # repair a tree, results into a directory
file_fixer broken.jpg --mode balanced -v      # byte-faithful output only
file_fixer corrupt healthy.png -o corpus/     # build a damaged corpus for development
file_fixer stress make Q.mp4 -o stress/       # Q-CUT60.mp4, Q-FLIP.mp4, Q-HOLE1M.mp4 ...: Q broken in 36 ways
file_fixer stress check stress/               # repair them all and compare each before and after (report.md)
file_fixer find-broken -r ~/Pictures --out out/       # copy damaged files into out/broken
file_fixer find-unsupported -r ~/Pictures --out out/  # copy files no strategy could fix into out/unsupported
file_fixer scan-profiles -r ~/Videos          # remember these cameras' encoder settings
file_fixer scan-profiles --list               # what is remembered
```

### Remembering a camera

A recording that lost its index cannot be read back without the decoder parameters the index
took with it, and those describe the *camera* rather than the recording. `scan-profiles` reads
them out of healthy footage once and keeps them in `~/.cache/file_fixer/profiles.json`
(`--profile-store` points elsewhere); every later repair consults that cache, so a file off a
camera scanned last month needs no `--reference` at all. A repair run adds whatever it learns
from its own batch. `--no-learn` turns the whole mechanism off.

`find-broken` and `find-unsupported` never write a repaired copy; they only scan, and copy
matching *originals* into `<out>/broken` or `<out>/unsupported`. `find-unsupported` runs the
same trial repair in memory (no disk write) and reports a file only when the format was
recognized but no candidate came back - a stronger claim than "the format is unknown".

Outcomes are distinct on purpose. `healthy` means verified intact, `unsupported` means the
format was recognized but this variant is beyond what the tool can check, and `unrecoverable`
means damaged with nothing salvageable. Exit codes follow: 0, 3 and 2 respectively, with 1 for
a partial recovery.

Common tasks have `just` recipes; run `just` for the list.

## Output naming and skipping already-fixed files

A repaired file is written as `<name>.fixedffile.<ext>`, next to the input by default; nothing
is written when no candidate clears the bar, and the input is never modified. Before a batch
run starts, two kinds of file are dropped from the input list rather than reprocessed:

- any file whose name already contains `fixedffile` - it is itself a previous output, not a
  fresh input;
- any file for which `<name>.fixedffile.<ext>` already exists - it was already fixed.

This makes re-running the tool over a tree it has already touched (or one mixing sources and
prior outputs) cheap: nothing gets redone. `find-broken` and `find-unsupported` apply the same
skip.

## Modes

Four independent capabilities sit underneath three presets:

| Capability | Meaning |
|---|---|
| `truncate` | discard data that cannot be validated |
| `reencode` | re-encode content, losing generational quality |
| `guess` | reconstruct structures that are missing entirely |
| `fill-gaps` | emit synthetic content in place of unrecoverable data |

| Preset | Capabilities |
|---|---|
| `safe` | none: structural repairs only |
| `balanced` | `truncate` |
| `aggressive` (default) | all |

`aggressive` is the default because a recovery tool that leaves content behind for want of a
flag is not doing its job. It is not a licence to invent: every candidate still carries a
fidelity label, and a byte-faithful one within `--lossless-threshold` of the leader still wins.
Use `--mode balanced` when the output must be a subset of the input and nothing else.

Any capability can be overridden: `--mode safe --allow truncate`, `--mode aggressive --deny
reencode`. `--deny` wins a conflict.

## How a winner is chosen

Candidates are compared lexicographically, **amount of recovered content first**, then
decoder errors, then whether the output decodes cleanly and its streams are complete. A
byte-faithful candidate beats a reconstructed one whenever it holds at least
`--lossless-threshold` (default 0.9) of the leader's content. Every candidate that contains
reconstructed content says so, and the JSON report names the affected ranges.

## Recovering content, not inventing it

- **PNG** - chunk checksums separate truncation (surviving bytes are original) from alteration
  (anything derived from a broken checksum is invention). The lossless path is fed only the
  verified prefix; aggressive mode still salvages the rest, labelled reconstructed. When the
  header is destroyed, a valid row stride is derived from which candidates make every
  decompressed row start with a plausible filter byte.
- **JPEG** - Huffman codes are self-synchronizing, so a scan can run to completion at the wrong
  offset and look successful while being wrong. Alignment against the scan's end marker
  distinguishes `Whole` / `Truncated` / `Interrupted` / `Desynchronized`; only `Truncated`
  proves no byte changed and earns the lossless label. A destroyed header cannot be derived (the
  quantization/Huffman tables live there) and instead comes from a `--reference` file of the
  same provenance.
- **MP4, AVI, MKV** - candidates are built by copying packets, never re-encoding, and judged by
  decoding them: a decoder complaint means concealment. When `moov` (the index) is missing,
  `--reference` or `--learn-from` supplies the decoder parameters needed to scan the raw stream
  for sample boundaries; audio, which has no sync word, is stepped over rather than recovered.
  An index that is merely *buried* inside an oversized `mdat` is freed instead, which keeps
  audio and timing - but only after checking that it describes the bytes it sits next to, since
  a recovery tool routinely glues the tail of one recording to the body of another. When that
  check fails because every offset is wrong by the *same* amount - a carve that began a few
  sectors out - the offsets are corrected rather than the index abandoned, and the recording
  comes back whole: measured on a file shifted by 4 KB, 830 of 830 frames bit-identical to the
  original with its audio intact, against 589 frames and 80 decoder complaints from the stream
  scan that was the only other option. A fragmented recording is cut at its last complete
  `moof`+`mdat` pair, which is structural and needs no decoder at all. Matroska
  has one strategy that needs no decoder at all: cutting after the last complete cluster and
  correcting the Segment's length field in place changes exactly four to eight bytes of the
  file and nothing else.
- **FLAC and ZIP** - the two formats that can prove their own content. A FLAC frame carries a
  CRC-16 over its own bytes and a ZIP member a CRC-32 over its contents, so "this survived
  intact" is a checksum rather than a judgement. Both also repeat their structure - a FLAC
  frame header restates the sample rate and channel count, a ZIP local header restates
  everything the central directory says - which is why a destroyed header costs metadata and
  not content.
- **GIF** - LZW codes are not self-synchronizing: a damaged code very quickly names a
  dictionary entry that does not exist yet. A healthy frame decodes to exactly the pixel count
  its descriptor promised, and that count is the format's checksum. Only the *length* of each
  dictionary entry is tracked, never the pixels, which makes the measurement exact and cheap.
- **BMP and WAV** - neither can prove anything about its content: there is no checksum, and a
  zeroed run is indistinguishable from black pixels or from silence. Such damage is reported
  `healthy`, which is the honest answer. What they can prove is *structure*, and that is where
  their real-world damage lives - a header that disagrees with the bytes behind it. When a BMP
  header is gone entirely the row length is recovered statistically, by finding the width at
  which the picture is vertically continuous and its neighbours are not, and the result is
  reported as reconstructed because that is a measurement rather than a proof.
- **TIFF and WebP** - strips and chunks are independently coded, so whichever ones survive are
  whole. Neither format can salvage a *partial* one: half a VP8 bitstream decodes to nothing,
  and a file that opens to an empty canvas is worse than an honest failure.
- **PDF** - objects announce themselves, so the cross-reference table can be written again from
  the file's own contents. Two things are checked before a repair is offered: that a catalog
  can be found (a document without one opens to nothing), and, when a catalog has to be
  synthesized, that the pages listed still have their content streams.

## Development

```sh
just check      # fmt, clippy, tests
just fix        # requires a nightly toolchain for import grouping
just publish    # tests, clippy, dry run, then publishes file_fixer and file_fixer-cli after a capital Y
just samples    # build one healthy sample per format in tmp/samples
just corpus     # damage every sample every way, into tmp/corpus
just matrix     # refresh the committed recovery snapshot in metrics/
just verify     # end-to-end recovery check against an independent decoder
just real-files ~/Pictures   # check the tool does not libel healthy files it did not create
```

Samples are synthesized rather than committed: `scripts/make_samples.py` draws a test pattern
and a tone with ffmpeg, and assembles the ZIP and PDF itself, so the corpus is reproducible
anywhere and the repository holds no binary fixtures. Several tests skip themselves when the
sample they need is absent, so run `just samples` before `just test` for full coverage.

`file_fixer stress make` breaks one healthy file in 36 different ways by byte surgery alone (cut at 90 to 1 percent, the start dropped, flipped bits, zeroed and noisy ranges, holes cut out, garbage inserted, a chunk duplicated or swapped, junk or zeros appended; `--list` names them). `file_fixer stress check` repairs every copy and prints, for each, what a decoder makes of the file before and after (pictures, errors, a flat picture), how many of the pictures of the original are still there, and a verdict: `IMPROVED`, `same`, `WORSE`, `NOT FIXED`, `LIES` (the repair says fixed, the content says otherwise) or `HANGS` (a strategy ignored its time budget). The table is also written to `report.md` in the directory.

The damage generator (`file_fixer corrupt`) is deterministic: the same input, damage class and
seed always produce the same bytes, and it records which ranges stopped being trustworthy.
Tests use that ground truth to assert the strong property, that a lossless repair reproduces
the undamaged region bit for bit.

`scripts/recovery_matrix.py` turns that into a number that can be diffed. Recovery quality is
otherwise invisible to a test suite - a strategy that quietly stops finding half the frames
still passes every assertion about not inventing content - so the table is committed and a
change in it shows up in review.

## Known gaps

- **JPEG** - progressive and lossless variants are declined, not repaired; `RSTn`
  resynchronization past a damaged restart interval is not built.
- **MP4** - audio is stepped over rather than recovered when the index is rebuilt from a raw
  stream scan: AAC has no sync word, so its chunks can be skipped but not identified. A
  fragmented recording that lost `moov` entirely is cut at its last whole fragment but not
  rebuilt around one.
- **Carved collections** - a recovery tool carves a *region of disk*, not a file, so one output
  can hold several recordings glued together, each with an index describing bytes that are
  somewhere else. Measured on a 189-file PhotoRec collection: 81 files carried an index that
  matched nothing around it, 33 held more than one recording, and only 2 had an index that fit
  in place. Those all fall back to the stream scan, which recovers the video but not the audio
  or the original timing. Splitting such a carve into its separate recordings is not built.
- **AVI** - a rebuilt container holds the picture only. A stream header has to state a sample
  rate, a channel count and a codec, and a bare run of audio chunks says none of those. Nothing
  in the surviving bytes records the frame rate either, so without `--reference` the result
  plays at an assumed 25 fps - every frame present and in order, at the wrong speed. A recording
  larger than four gigabytes is written as far as AVI's 32-bit size fields reach and reported
  incomplete; the OpenDML extension that describes such files is not written.
- **TIFF** - a truncated file whose directory sat at the end (which is what libtiff and
  ImageMagick write) has nothing left pointing at its strips. Pass `--reference` with a healthy
  file of the same geometry and the uncompressed case comes back; a compressed one cannot,
  because strip lengths were only ever recorded in the directory that is gone.
- **WebP** - a still image cut in half is unrecoverable without a VP8 decoder carrying its own
  probability state.
- **PDF** - encrypted documents have their object streams left alone, so objects packed inside
  them stay invisible to a rebuilt table.

## License

MIT OR Apache-2.0

## Documentation

- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)
- [`docs/DECISIONS.md`](docs/DECISIONS.md)
- [`docs/TODO.md`](docs/TODO.md)
