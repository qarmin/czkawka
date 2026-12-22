# TODO

## Video

- The library and the CLI no longer use ffmpeg; what vidia lacks is listed in `EXTERNAL_DEPS.md`. Once vidia gives the macroblock position of the first error, restore the size and quantiser search of `mp4_refine` (`video::first_picture`).
- Compare the own MP4 strategies (`relink`, `fragments`, `rebuild`) with `vidia::repair` on a larger corpus of real files and delete the ones it covers (`scripts/compare_repair.sh`).
- MPEG program streams with a damaged header recover 63 of 75 frames; a tolerant remux got all of them.
- The dev scripts (`verify_recovery.py`, `check_real_files.py`, `mp4_forensics.py`, `make_samples.py`) and the `justfile` samples and demo recipes still call ffmpeg as an independent decoder and a sample generator; port them to `vidia` when it has the same verdicts.
- The blind rebuild without `first_picture` positions: measure how many of the index-less H.264 cases it still solves (`just demo-rebuild`).

## Found by `file_fixer stress check` (on a 5 MB H.264 MP4, 36 damages)

- `mp4_rebuild_index` ignores the time budget: with `--budget 20` it ran for over 250 seconds on `FLIP` (100 flipped bits), `SCATTER` (200 holes of 512 zero bytes), `CUTHEAD1K` (the first 1 KiB dropped) and `NOISEHEAD4K` (the first 4 KiB random). The strategy has to poll `should_stop` in its search loops.
- A file that lost its start is not repaired: `CUTHEAD10`, `ZEROHEAD` (first 64 KiB zero) and `CUTHEAD1K` (once it ends) give no output, although the media data after the start is intact; `INSERTHEAD` and `NOISEHEAD32` do work through `mp4_relink`.
- Damage inside the media data (`ZERO4K`, `ZERO1M`, `ZERO10`, `NOISE4K`, `NOISE1M`, `SCATTERBIG`, `ZEROTAIL`) is "repaired" by `mp4_vidia` into a file with the same decode errors and the same frames; check whether cutting out or concealing the damaged frames gives a file that decodes without errors.
- `FLIPMANY` (20000 flipped bits) decodes into a flat picture before and after the repair.
- `SWAP` (two 64 KiB chunks exchanged) and `FLIP1` leave one decode error and 83 and 95 percent of the original pictures, whatever the strategy.
- Run `just stress <file>` on more files (MKV, AVI, MPEG, JPEG, PNG) and add what they find here.

## Tests

- The JPEG tests need `tmp/Rome.jpg`, which is not in the repository, and silently pass without it (an empty sample returns early). Make them fail loudly or generate their own fixture.
- Evaluate whether imagia `Decode::partial` with `DecodeReport::extent` could replace the row-by-row PNG decode in `src/formats/png_image.rs` (needs: ignore CRC errors, ignore a malformed text chunk, interlaced files reported, the original `Info` kept for re-encoding).

## Python lints to fix gradually

These ruff rules are in the `ignore` list of `pyproject.toml` because they fire in code that predates the rule set. Fix the sites, then delete the line from the list (counts are from the time of adoption).

- `ANN001` (unannotated-parameter): 105 sites
- `ANN201` (missing-return-annotation-for-public-function): 54 sites
- `PTH118` (os-path-join): 13 sites
- `RUF005` (collection-literal-concatenation): 11 sites
- `S603` (subprocess-without-shell-equals-true): 11 sites
- `PLR2004` (magic-value-comparison): 10 sites
- `PLW1510` (subprocess-run-without-check): 9 sites
- `PTH123` (builtin-open): 8 sites
- `PTH119` (os-path-basename): 8 sites
- `PTH122` (os-path-splitext): 8 sites
- `S607` (start-process-with-partial-path): 8 sites
- `PTH103` (os-makedirs): 7 sites
- `CPY001` (missing-copyright-notice): 5 sites
- `EXE001` (non-executable-file-with-shebang): 4 sites
- `PTH113` (os-path-isfile): 3 sites
- `ANN204` (missing-return-annotation-for-special-method): 2 sites
- `ANN205` (missing-return-annotation-for-static-method): 2 sites
- `PTH208` (os-listdir): 2 sites
- `PTH110` (os-path-exists): 2 sites
- `PTH112` (os-path-isdir): 2 sites
- `B905` (zip-without-explicit-strict): 2 sites
- `C901` (complex-structure): 1 sites
- `ISC004` (implicit-string-concatenation-in-collection-literal): 1 sites
- `PLC0415` (import-outside-top-level): 1 sites
- `E501` (line-too-long): 1 sites
- `SIM115` (open-file-without-context-manager): 1 sites
- `PTH120` (os-path-dirname): 1 sites
- `PTH202` (os-path-getsize): 1 sites
- `PLW2901` (redefined-for-or-with-target): 1 sites
