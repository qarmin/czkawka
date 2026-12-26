# TODO

## Verify

- Krokiet table: the first press on a column resize handle is ignored until another press hit the table (sort area or row); reproduced in `src/ui_tests.rs` (`warm_up_table`) and with xdotool, cause unknown
- Krokiet table: light theme, narrow columns (header shows "."), saving and restoring both width sets, migration of old per-preset sizes were not checked
- Krokiet parallel scans: code compiles and is only unit-tested by `cargo test`; run several tools at once in the GUI and check progress per tab, stopping one tab, the finished-tab highlight, summary and info text restored on tab switch, CPU and disk contention with big scans, settings changes during a scan, the Clean button of the cache popup disabled while a scan or action runs, cache saved through a `.tmp` file and rename

- Bundled CJK font (`bundled_cjk_font`): checked only in Krokiet on Xvfb (zh-CN, zh-TW, ja, ko look right, no font installed); the zelazo apps (`krokiet_zelazo`, Cedinia) compile but were not run with it, and the Android build was not compiled at all. The zelazo `font_bytes` API has no per language Han variant order (the first family of the collection wins), so Japanese and Chinese may share shapes there. The Slint API is `unstable`, so a Slint update can break `krokiet/src/bundled_font.rs`.
- Krokiet scan scope sets and presets: checked by hand in the GUI under Xvfb only (delete preset, new set, delete set warning, scope window with overrides); not checked: Duplicate and Rename of a set, folders text editing with `ref:`, Save as new set, Set as default changing tools that follow it, CLI folders (the `Imported` set), loading a preset file written before the sets existed, light theme, the narrow window
- Krokiet help text for scan scope and presets was written, not reviewed in the Help window

## File Search

- Verify: krokiet and cedinia File Search screens have been compiled and unit tested, but not checked visually (layout, long press selection on a touch device, context menu position).
- Verify: File Search on a scan of millions of entries (memory, filter and sort latency, selection of everything); compare with `cargo bench -p czkawka_core --bench file_search_benchmark`.
- CLI: a `file-search` subcommand (`--query`, `--regex`, `--category`) on top of `Filter`.
- Filter: glob mode (`*.jpg`) next to plain text and regex.
- Krokiet File Search: the Type column of the list is still text (it shows the category name), while the toggles above are icons; decide together with the list redesign.

## File fixer (MP4)

- Rebuild without moov and with a reference from another recording can still give wrong colours for encoders other than x264: `chroma_qp_index_offset` and the other picture parameter set fields that do not change how slices parse are not detectable by decoder errors (x264 states them in its SEI, see `mp4_x264.rs`). Needs a chroma plausibility measure to choose between PPS variants.
- Rebuild with no reference, no in-band set and no learned profile works only for x264 streams (`mp4_x264_profile.rs` builds the sets from the SEI options or typical x264 defaults, `mp4_refine.rs` searches picture size and quantiser, about 60 s per file, frame rate assumed 30 fps). Hardware encoders and HEVC need a blind SPS/PPS search that does not exist yet.
- HEVC slice headers are not validated against the parameter sets (only H.264 is).
- The joint size and quantiser search (`size_and_qp_search` in `mp4_refine.rs`) first measures the macroblock grid from the first keyframe (`ffmpeg::first_picture`: a 3840x2160 decode errors on the real row width, a picture of that width concealing the rest gives the height), so sizes outside `COMMON_SIZES` work but come out padded to whole macroblocks (the crop is unknown); otherwise it tries `LIKELY_SIZES` and the rest of `COMMON_SIZES`. A guessed repair that still complains on more than a tenth of the frames is rejected as unrecoverable. 4:4:4 streams (Android emulator captures) are not recovered.
- A reference from a different encoder profile (different quantiser and profile at once) is not repaired: coordinate descent cannot fix several wrong fields together.
- A blind rebuild of a 3840x2160 CAVLC x264 stream (ultrafast preset, generated with ffmpeg from a 10 s clip) keeps only the first 26 of 240 frames: the scan stops there, cause unknown.
- The per-file time budget is wall-clock, so a batch of dozens of files on one rayon pool starves the blind MP4 rebuilds (12 of 74 test files came out unrecoverable that repair fine alone). Needs a budget that does not count the time spent waiting for a child process slot or for the CPU.
- `czkawka_core` depends on `file_fixer` by the path `../../file_fixer`, which a CI checkout does not have: publish the crate or use a git dependency (and pin a revision) before the CI jobs of this repository are expected to build.
