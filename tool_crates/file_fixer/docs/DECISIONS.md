# Decisions

## Goals

- Recover as much content as the data allows from damaged media files, honestly: a result that is not a real repair is declined instead of reported as success.
- Library plus CLI, one module per format in `src/formats/`.

## Design

- Repair is a search, not a fixed pipeline: each format proposes strategies, every strategy produces a candidate output, candidates are scored and the best wins. Why: for a damaged file, "cut at the last verifiable point" and "resynchronise past the damage" are both defensible and which is better depends on the file.
- Formats that cannot be repaired meaningfully (animated PNG, progressive and lossless JPEG) are recognised and declined, because a poster frame is not a repair.
- Container families share strategies: MOV, M4V, 3GP, HEIC and HEIF ride on the ISO-BMFF strategies of MP4.
- Damage is simulated in `src/corrupt.rs` so every strategy can be tested against known corruption, and recovery is measured (`metrics/`).

## Technology

- `memmap2` for input files, `rayon` and `jwalk` for processing whole directories in parallel.
- Hand written parsers for the container formats; `imagia` (JPEG) and `miniz_oxide` (deflate, PNG filters and writer are own code) only where a real decoder is needed to verify a candidate.
- `clap` derive for the CLI, `serde_json` for the machine readable report.
