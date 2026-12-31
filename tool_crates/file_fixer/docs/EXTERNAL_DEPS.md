# External dependencies

Problems in external projects and pitfalls of the libraries used here. The file describes the current state only: an entry goes away the moment it is fixed upstream or stops applying. Nothing is reported automatically: the maintainer reports, and after reporting the status changes to `reported - <link>`.

## To report

### vidia 0.1.0 (git rev 9a4379a8, not on crates.io)

Report at: https://github.com/qarmin/rust-multimedia/issues

| What | Where in file_fixer (workaround) | Status |
|------|----------------------------------|--------|
| Not on crates.io, so `just publish` of `file_fixer` and `file_fixer-cli` cannot succeed (a git dependency is refused by `cargo publish`). Fix: release vidia, then switch `Cargo.toml` to the version | `Cargo.toml` (`vidia = { git = ... }`) | |
| No position of the first damaged macroblock and no count of concealed macroblocks per decoded picture. `Frame::damaged` is a yes or no only. The blind rebuild of an index-less H.264 recording searches the picture width, height and quantiser by decoding a probe per candidate size and needs a number that is 0 for the right size and grows with the error | `video::first_picture` (`error_at` is always `None`, `concealed_macroblocks` is 0 or 1); `mp4_refine` falls back to `LIKELY_SIZES` and `COMMON_SIZES` | |
| `vidia::repair` returns nothing for an MPEG program stream with a damaged header (`clip.mpg` with `corrupt --kind header`), while a tolerant remux decoded 75 of 75 frames. Own strategies reach 63 | `video_repair.rs` (`mpeg_vidia` finds nothing; the own `mpeg` strategies cover part of it) | |
| `vidia::repair` returns nothing for an index-less HEVC MP4 truncated at 20, 50 or 80 percent when no reference is given. The own rebuild guesses SPS/PPS from the stream and recovers 7, 30 and 48 frames | `mp4_rebuild` and `mp4_elementary` (own code wins; `mp4_vidia` only competes) | |
| `vidia::edit::trim` has no frame rate option for a bare stream (m4v, h263, mjpeg, H.264 Annex B) wrapped into MP4, and the wrapping only works when vidia detects the stream by its bytes | `video::mux_elementary_stream` passes the container only; the rebuilt recording gets vidia's default rate instead of the one of the source | |
| B-frame reordering (`ctts`) of a rebuilt stream is up to `trim`; unverified for index-less recordings with B-frames | `mp4_rebuild` (check the result of `just demo-rebuild` on a B-frame file) | |

### imagia 0.4.1

Report at: https://github.com/qarmin/rust-multimedia/issues

| What | Where in file_fixer (workaround) | Status |
|------|----------------------------------|--------|
| No PNG decode that stops at the damage and keeps the file's own layout. Missing: rows decoded so far when the stream breaks (`Decode::partial` with `DecodeReport::extent` may do it), decoding while ignoring a bad checksum and a malformed text chunk, an interlaced file reported instead of failing, palette (`PLTE`), `tRNS` and 1/2/4 bit depths kept (`Image` has only Gray, GrayAlpha, Rgb and Rgba), and a PNG writer for the same layout that carries the colour chunks over. Without them the PNG repair cannot drop the `png` crate and uses its own small codec | `src/formats/png_codec.rs`, `png_image.rs` (own header, unfilter, writer; inflate in `deflate.rs`) | |

## Pitfalls (not bugs)

### Test files for the vidia gaps (dev scripts)

The test files are made with `just`, from the `file_fixer` root. ffmpeg is needed only by these dev scripts, never by the library or the CLI.

| What | Where in file_fixer (workaround) | Status |
|------|----------------------------------|--------|
| Healthy samples of every format: `just samples` (runs `scripts/make_samples.py tmp/samples`, ffmpeg draws the picture and the tone) | `tmp/samples/clip.{mp4,mkv,avi,mpg}`, `clip_hevc.mp4`, `clip_frag.mp4` | |
| Damaged corpus: `./target/release/file_fixer corrupt tmp/samples/clip.mpg tmp/samples/clip_hevc.mp4 -o tmp/vcorpus --seed 1`. The standard damage set is in the names: `header`, `truncate_keep0.20/0.50/0.80`, `random`, `zero`; `--truncate 0.5` or `--zero-bytes 4096` make a single kind | `tmp/vcorpus/` (36 files for all samples) | |
| Compare file_fixer with `vidia repair` on the corpus: build the vidia CLI (`cargo build --release --manifest-path <rust-multimedia>/vidia/cli/Cargo.toml --target-dir tmp/vidia_target`), then `VIDIA_BIN=tmp/vidia_target/release/vidia scripts/compare_repair.sh tmp/vcorpus`. The table lists the frames and the decoder errors of each tool | `scripts/compare_repair.sh` | |
| A fixture of the MPEG gap: `file_fixer corrupt tmp/samples/clip.mpg -o tmp/vcorpus`, take `clip__header_len32b_seed1.mpg`; `vidia repair` on it gives no output | | |
| A fixture of the HEVC gap: `file_fixer corrupt tmp/samples/clip_hevc.mp4 --truncate 0.5 -o tmp/vcorpus` (the index at the end is lost, there is no reference) | | |
| A recording without index for the blind rebuild: `just demo-rebuild` cuts `tmp/a.mp4` at 60 percent; the same by hand: `python3 -c "d=open('tmp/a.mp4','rb').read(); open('tmp/no_index.mp4','wb').write(d[:len(d)*60//100])"` | `justfile` | |
| A faststart MP4 and an AVI of the same clip: `ffmpeg -i tmp/a.mp4 -c copy -movflags +faststart tmp/a_fast.mp4`, `ffmpeg -i tmp/a.mp4 -c copy tmp/a.avi` (done by `just samples`) | | |
| An audio-only m4a (no unit test uses it any more, because the test fixture needed ffmpeg): `ffmpeg -f lavfi -i sine=frequency=440:duration=2 -c:a aac tmp/tone.m4a` | | |
| A JPEG that relies on the standard Huffman tables: imagia `Encode::Jpeg` already writes one, the test builds it in process; `ffmpeg -huffman default` makes the same | `formats/jpeg.rs` test `a_file_relying_on_the_standard_huffman_tables_is_not_called_damaged` | |
| The independent check of results still uses ffmpeg and ffprobe: `scripts/verify_recovery.py`, `scripts/check_real_files.py`, `scripts/mp4_forensics.py`. Replace them with `vidia check` and `vidia probe` once those give the same verdicts | `scripts/` | |
