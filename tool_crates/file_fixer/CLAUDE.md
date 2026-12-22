# file_fixer

Repairs damaged media files, recovering as much as the data allows. Each format proposes strategies, every strategy produces a candidate, candidates are scored and the best wins. Library plus CLI. `README.md` lists the supported formats.

## Where things are

- `src/formats/` one module per format, `src/engine.rs` strategy search and scoring, `src/candidate.rs` candidates, `src/corrupt.rs` damage simulation for tests, `src/report.rs` output. Workspace: the library is the root crate, `cli/` is the `file_fixer-cli` crate (binary `file_fixer`) with the command line.
- `cli/tests/` integration tests of the binary, `scripts/` Python helpers for building the sample corpus and checking real files (see `scripts/README.md`), `metrics/` generated recovery measurements.
- `README.md` what it is, for whom, quick start.

## Docs

- `docs/ARCHITECTURE.md` modules, data flow and formats; read before touching more than one module.
- `docs/DECISIONS.md` design decisions with the reason for each, non-goals and open questions; read before changing the design.
- `docs/TODO.md` what is missing, to fix or to verify, grouped by area; read when picking the next task and update it in the same commit as the work.
- `docs/COMPARISONS.md` feature matrix against similar applications or libraries, with exact versions.
- `docs/EXTERNAL_DEPS.md` problems in external projects, workarounds and their status; add an entry as soon as you hit one.

## Workflow

Global rules apply. While editing run `just fix-noformat` and check only what the change touches; `just fix` and `just lint` before a commit. Lints come from `Cargo.toml` (suppress only with `#[expect(lint, reason = "...")]`).
