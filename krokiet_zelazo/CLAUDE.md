# krokiet_zelazo

Experimental port of Krokiet to [zelazo](https://github.com/qarmin/zelazo) (pure Rust GUI framework, Elm-style). It is NOT a member of the czkawka cargo workspace (root `Cargo.toml` excludes it): own `Cargo.lock`, own `target/`, own `justfile`. It uses `czkawka_core` by path, so the scanning engine is shared. Goals: a very good port (look 1:1 with Krokiet, real scans, a mock mode, wide tests, CI binaries named `EXPERIMENTAL_*_zelazo*`) and a real-world exercise of zelazo, so every gap found goes to `docs/EXTERNAL_DEPS.md` or `docs/TODO.md`.

Everything (code, comments, docs, commits) is in English. The root `CLAUDE.md` rules apply (no `[AI]` prefix for the owner, never edit `CHANGELOG.md`).

## Where things are

- `src/` the application (`Krokiet` is the zelazo `App`), `src/backend/` the real scans and file actions on `czkawka_core`, `data.rs`/`samples.rs` the mock data, `widgets/` the Krokiet look on zelazo primitives (tokens, table, menus, icons), `tests/` harness tests.
- Two sources of data chosen at runtime (`Source`): real (default) and mock (`--mock`, `Krokiet::mock()`): the mock never touches the disk, so every button including delete is safe. Tests and screenshots use the mock unless they test the backend.
- zelazo is a git dependency on https://github.com/qarmin/zelazo (default branch); `just update-zelazo` moves the locked revision, `just upgrade` bumps everything. Never push to the zelazo repository without asking.
- Symphonia comes from `qarmin/Symphonia` branch `all_decoders` (PR 635) through `[patch.crates-io]` in `Cargo.toml`; every `symphonia-*` crate has to be listed there.

## How to work

- `just run`, `just run-mock`, `just shot --state duplicates` (picture into `tmp/screens`), `just lint-noformat` after each change, `just lint` before a commit, `just test` (one test: `just test <name>`).
- `just capture [--mock]` runs the real window and records into `tmp/capture/<time>/` the messages the user causes (`messages.tsv`, with the time `update` took), every frame with its stage times (`frames.jsonl`) and a samply profile (`samply load <dir>/profile.json.gz`, needs `perf_event_paranoid <= 1`); read it to judge performance instead of guessing.
- Look at the PNG after every visual change; compare with Krokiet (`just screens` in the repo root).

## Docs

- `docs/DECISIONS.md` design decisions and open questions; read before changing the design.
- `docs/ARCHITECTURE.md` modules and data flow.
- `docs/TODO.md` what is missing or to verify.
- `docs/COMPARISON.md` how the port is compared with Krokiet (screenshots, data_storer) and the open differences; read before visual work.
- `docs/EXTERNAL_DEPS.md` problems in zelazo, Symphonia, cargo and other dependencies, with workarounds.
