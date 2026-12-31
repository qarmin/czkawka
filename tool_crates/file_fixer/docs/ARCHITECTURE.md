# Architecture

A workspace of two crates. `file_fixer` (the root, `src/`) is the library and only returns data; `file_fixer-cli` (`cli/`, binary `file_fixer`) holds all user-facing printing: `cli/src/main.rs`, `cli.rs` (arguments) and `progress.rs` (live progress for batch runs). The library is also embedded in czkawka, which is why it has no CLI dependencies and carries `cancel.rs` and `action.rs`.

## Repair flow

1. `io.rs` reads a damaged file without trusting anything it says about itself.
2. `format.rs` detects the format; the matching module in `formats/` proposes strategies.
3. `engine.rs` generates a candidate output for every strategy, scores the candidates and selects one. `candidate.rs` holds the candidate type and the rule that picks the winner.
4. `output.rs` decides where the repaired file goes and writes it; `report.rs` tells the user what happened. `action.rs` names what the winning strategy did in terms a user can read. `cancel.rs` is the process-wide cancellation flag (handed to vidia as well), the child process time limit and the cap on concurrent ffmpeg children. `watcher.rs` logs a warning for strategies that run long.

## `formats/`

One family of modules per format, named `<format>.rs` (strategies) plus helpers by responsibility:

- PNG: `png_codec` (header, filters, writer), `png_chunks` (chunk validation), `png_image` (row decoding and writing), `png_rebuild` (header reconstruction).
- JPEG: `jpeg`, `jpeg_markers`, `jpeg_scan` (entropy-coded data walk), `jpeg_integrity`, `jpeg_geometry`, `jpeg_tables`, `jpeg_recover`, `jpeg_rebuild`, `jpeg_assemble`.
- ISO-BMFF (MP4, MOV, M4V, 3GP, HEIC, HEIF): `mp4`, `mp4_boxes`, `mp4_relink`, `mp4_fragments`, `mp4_rebuild`, `mp4_scan` (NAL units in an index-less file), `mp4_slice`, `mp4_sps`, `mp4_picture_size`, `mp4_refine`, `mp4_variants`, `mp4_x264` and `mp4_x264_profile` (reading the pictures and encoder settings out of the raw stream), `mp4_elementary`, `mp4_profile` and `mp4_profile_store` (what a healthy file from the same source tells about a broken one, remembered between runs).
- AVI and RIFF: `avi`, `avi_scan`, `avi_rebuild`, `riff`, `wav`, `webp`.
- Matroska: `mkv`, `ebml`. MPEG program streams: `mpeg`, `mpeg_packs`.
- Others: `bmp`, `gif`, `gif_blocks`, `tiff`, `tiff_ifd`, `flac`, `flac_frames`, `pdf`, `pdf_objects`, `zip`, `zip_entries`, `deflate` (decompression that may stop part way).
- `video.rs` answers every question about a video in process with `vidia` (probe, decode report with the problems of the container and of the coded pictures, picture hashes, flatness); `video_repair.rs` is the strategy that runs `vidia::repair` (with and without kept damaged pictures, with each reference) for MP4, MKV, AVI and MPEG.

## Testing support

- `corrupt.rs` is a deterministic damage generator: truncation, bit flips and similar, used by tests and the recovery measurements in `metrics/`.
- `tests/` integration tests; `scripts/` Python helpers build the sample corpus and check real files (see `scripts/README.md`).
