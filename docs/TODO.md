# TODO

## Verify

- Krokiet parallel scans: code compiles and is only unit-tested by `cargo test`; run several tools at once in the GUI and check progress per tab, stopping one tab, the finished-tab highlight, summary and info text restored on tab switch, CPU and disk contention with big scans, settings changes during a scan, the Clean button of the cache popup disabled while a scan or action runs, cache saved through a `.tmp` file and rename

- Bundled CJK font (`bundled_cjk_font`): Krokiet and Cedinia compile with it but were not run with it, and the Android build was not compiled at all. The zelazo `font_bytes` API has no per language Han variant order, so Japanese and Chinese may share shapes.
- Krokiet scan scope sets and presets: checked by hand in the GUI under Xvfb only (delete preset, new set, delete set warning, scope window with overrides); not checked: Duplicate and Rename of a set, folders text editing with `ref:`, Save as new set, Set as default changing tools that follow it, CLI folders (the `Imported` set), loading a preset file written before the sets existed, light theme, the narrow window
- Krokiet help text for scan scope and presets was written, not reviewed in the Help window

## File Search

- Verify: krokiet and cedinia File Search screens have been compiled and unit tested, but not checked visually (layout, long press selection on a touch device, context menu position).
- Verify: File Search on a scan of millions of entries (memory, filter and sort latency, selection of everything); compare with `cargo bench -p czkawka_core --bench file_search_benchmark`.
- CLI: a `file-search` subcommand (`--query`, `--regex`, `--category`) on top of `Filter`.
- Filter: glob mode (`*.jpg`) next to plain text and regex.
- Krokiet File Search: the Type column of the list is still text (it shows the category name), while the toggles above are icons; decide together with the list redesign.

## Removing Symphonia, rodio

- Tests of Video Optimizer, Similar Videos and Same Music in Krokiet (`krokiet/tests/real_backend.rs`) were removed with ffmpeg that made their media; bring them back with small fixture files.

## Bugs (from code review, not reproduced with tests yet)

- Duplicates and Similar Images: `filter_hard_links` (`czkawka_core/src/tools/duplicate/mod.rs`) keys on the inode only (Unix) or the file id without the volume serial (Windows), so different files on different disks or mounts are taken for hard links and dropped from results; it is on by default (`hide_hard_links`). Key must be `(dev, ino)` / `(volume, file_id)`.
- EXIF Remover: `write_cleaned_file` (`exif_remover/core.rs`) overwrites the original with `fs::write` (truncate first), so a crash or full disk destroys the photo; write to a temp file and rename. The non-override mode silently overwrites an existing `czkawka_cleaned_exif.*` file. `fs::read` of whole files in parallel can use a lot of RAM.
- Empty Folders: `remove_folder_if_contains_only_empty_folders` checks and then calls `remove_dir_all` (race, a new file is deleted without trash); remove from the leaves with `remove_dir` instead.
- Empty Folders scan: `common_get_entry_data` / `file_type()` failures use `continue` without marking the folder as not empty, so a folder with unreadable entries can be reported empty.
- `trash_delete` with feature `xdg_portal_trash` opens the path with `.write(true)`: fails for folders (EISDIR) and read-only files.
- Hardlinking progress (`common/deletion.rs`): `entries_to_check` counts files but `files_processed` counts groups, so the bar does not reach 100%.
- Reference folders in `delete_advanced_elements_and_add_to_messages`: a group of 2 (reference + 1) always deletes the other file, even for `AllExcept*`, while a group of 3 keeps one non-reference file; `unreachable!` / `remove(0)` panic on groups smaller than 2.
- Selection by date/size uses `sort_unstable_by_key`, so ties (copied files with equal mtime) pick a random file; use a stable sort with the path as the last key.
- Bad Names and Bad Extensions renames: `exists()` then `rename` race (rename overwrites on Unix); on case-insensitive filesystems `A.txt` -> `a.txt` is always refused.
- `fix_bad_names` and EXIF `fix_files` use `mem::take` on the results, so after Stop the unprocessed entries disappear from the list.
- Broken Files: `Err(_) => None` on open failure hides unreadable files without any warning; JSON, XML and similar checks read whole files with no size limit.
- `make_hard_link` / `make_file_symlink` return `Err` when only the final `remove_file(temp)` fails, although the link exists and `*.czkawka_tmp` stays behind.
- `hash_calculation` treats `ErrorKind::Interrupted` as a file error (`read_filling` handles it).
- Video optimizer `replace_original`: when removing the original fails after the rename both files stay but an error is returned; the new file loses permissions, owner and mtime of the original.
- CLI: a second Ctrl+C is ignored (no forced exit), the handler is set after the worker thread starts, a stopped scan exits with 0 or 11 instead of 130.
- `check_if_folder_contains_only_empty_folders`: the error for an unreadable subfolder names the parent path.

## Performance

- Duplicates: files up to `2 * PREHASHING_BUFFER_SIZE` are fully read by the prehash and then hashed again; reuse the prehash as the full hash for them.
- Duplicate and other caches are rewritten completely on every scan; incremental writing would help with millions of entries (issue #626).
- Broken Files and EXIF Remover: stream or limit the size instead of `fs::read` per thread.

## Features

- Duplicates cache validation by more than path, size and mtime (inode, ctime or a sample), as an option.
- Non-UTF-8 file names are skipped with a warning; document it in DECISIONS or support `OsString` paths.
- Optional symlink following (issue #274); symlinks and reflinks as an alternative to hard links (issue #149).
- Ignore list for chosen files or groups (issue #221); loading earlier `results_*.json` instead of rescanning (issue #269).
- CLI: confirmation or `--yes` for deleting, a summary of the space gained, `file-search` subcommand.
- Same Music: option to check entries with empty titles, configurable chromaprint preset.
- Keep mtime and permissions after EXIF removal and transcoding.
- Name comparison in Duplicates with Unicode normalization (NFC/NFD).
- Video optimizer hardware encoding and `Speed` setting (see `EXTERNAL_DEPS.md`).
## File fixer (MP4)

- Rebuild without moov and with a reference from another recording can still give wrong colours for encoders other than x264: `chroma_qp_index_offset` and the other picture parameter set fields that do not change how slices parse are not detectable by decoder errors (x264 states them in its SEI, see `mp4_x264.rs`). Needs a chroma plausibility measure to choose between PPS variants.
- Rebuild with no reference, no in-band set and no learned profile works only for x264 streams (`mp4_x264_profile.rs` builds the sets from the SEI options or typical x264 defaults, `mp4_refine.rs` searches picture size and quantiser, about 60 s per file, frame rate assumed 30 fps). Hardware encoders and HEVC need a blind SPS/PPS search that does not exist yet.
- HEVC slice headers are not validated against the parameter sets (only H.264 is).
- The joint size and quantiser search (`size_and_qp_search` in `mp4_refine.rs`) first measures the macroblock grid from the first keyframe (`ffmpeg::first_picture`: a 3840x2160 decode errors on the real row width, a picture of that width concealing the rest gives the height), so sizes outside `COMMON_SIZES` work but come out padded to whole macroblocks (the crop is unknown); otherwise it tries `LIKELY_SIZES` and the rest of `COMMON_SIZES`. A guessed repair that still complains on more than a tenth of the frames is rejected as unrecoverable. 4:4:4 streams (Android emulator captures) are not recovered.
- A reference from a different encoder profile (different quantiser and profile at once) is not repaired: coordinate descent cannot fix several wrong fields together.
- A blind rebuild of a 3840x2160 CAVLC x264 stream (ultrafast preset, generated with ffmpeg from a 10 s clip) keeps only the first 26 of 240 frames: the scan stops there, cause unknown.
- The per-file time budget is wall-clock, so a batch of dozens of files on one rayon pool starves the blind MP4 rebuilds (12 of 74 test files came out unrecoverable that repair fine alone). Needs a budget that does not count the time spent waiting for a child process slot or for the CPU.
- Cedinia has no UI for the file fixer (Repairable check, repair, find references).
- `tool_crates/file_fixer` depends on vidia by git, which crates.io refuses: `just file_fixer publish` works only after vidia is published; the blind MP4 rebuild still needs an `ffmpeg` binary (see `tool_crates/file_fixer/docs/TODO.md`).
