# krokiet

The desktop GUI of Czkawka, built on [zelazo](https://github.com/qarmin/zelazo). A member of the czkawka cargo workspace (shared `Cargo.lock` and `target/`), recipes in its own `justfile` (`just krokiet <recipe>` from the root, or `just <recipe>` here). It uses `czkawka_core` by path. The window draws with wgpu or glow (cargo features `wgpu` and `glow`, both default, chosen at run time, `ZELAZO_RENDERER` forces one); `mock` mode, wide harness tests and screenshots without a window.

Everything (code, comments, docs, commits) is in English. The root `CLAUDE.md` rules apply (no `[AI]` prefix for the owner, never edit `CHANGELOG.md`).

## Where things are

- `src/` the application (`Krokiet` is the zelazo `App`), `src/backend/` the real scans and file actions on `czkawka_core`, `data.rs`/`samples.rs` the mock data, `src/widgets/` the Krokiet look on zelazo primitives (tokens, table, menus, icons), `tests/` harness tests.
- Two sources of data chosen at runtime (`Source`): real (default) and mock (`--mock`, `Krokiet::mock()`): the mock never touches the disk, so every button including delete is safe. Tests and screenshots use the mock unless they test the backend.
- zelazo is a git dependency on https://github.com/qarmin/zelazo (branch `master`) and imagia comes from crates.io; `just update-zelazo` moves the locked revision, `just upgrade` bumps everything. Never push to the zelazo repository without asking.

## How to work

- `just run`, `just run-mock`, `just shot --state duplicates` (picture into `tmp/screens`), `just screens` (every tool and popup, dark and light, from `scripts/fixture.sh` files), `just lint-noformat` after each change, `just lint` before a commit, `just test` (one test: `just test <name>`).
- `just capture [--mock]` runs the real window and records into `tmp/capture/<time>/` the messages the user causes (`messages.tsv`, with the time `update` took), every frame with its stage times (`frames.jsonl`) and a samply profile (`samply load <dir>/profile.json.gz`, needs `perf_event_paranoid <= 1`); read it to judge performance instead of guessing.
- `just perf [--results N] [--tool KEY]...` is the reproducible counterpart of `capture`: `examples/perf_scenarios.rs` drives the mock with millions of generated results (every tool, `--results` default 2 000 000) like a user (wheel sweep, pointer walk, clicks, context menu, select, sort, popups, delete) in the harness without a window, writes every step with its frame stages to `tmp/perf/<time>/steps.tsv`, a summary (slowest phases first, `BASELINE=<old dir> just perf` adds the ratio to an earlier run) and a samply profile. The shared parts of the perf scripts live in zelazo: `zelazo::test::StepRecorder` and `tools/perf/` (window driver, summary, `perf.sh`). `just perf-window` runs the same scenario in the real window (needs a display) through its control socket (`scripts/perf_window.py`, requests are timed, the frames of the GPU renderer are in `capture/`). Add a step to the example (and the script) when a new slow interaction is found, so it stays measured.
- `just release-shots` makes pictures of the newest features of the mock for release notes into `tmp/release/krokiet/<theme>` (`scripts/release_shots.sh`; Cedinia has the same recipe, which composes four portrait screens into one 1920x1080 picture). `just release-shots-all` puts these and Cedinia's into one folder (`tmp/release/all`). `--light` draws the light theme in `--png`. `--state disk_realistic`, `disk_realistic_rings` and `file_search_realistic` use a big made-up home (`src/disk_realistic.rs`).
- `just film [script]` makes an MP4 of the mock from a TOML script in `films/` into `tmp/films/<script>/` (needs an `ffmpeg` binary on the dev machine; check a script first with `--film-check`, look at moments with `--film-frames`; format in zelazo `docs/FILMS.md`).
- Look at the PNG after every visual change (`just shot`, `just screens`).
- `assets/krokiet.ico` is the icon of the Windows executable (embedded by `build.rs`); regenerate it from the SVG of the desktop entry with `scripts/make_ico.sh`.

## Docs

- `docs/DECISIONS.md` design decisions and open questions; read before changing the design.
- `docs/ARCHITECTURE.md` modules and data flow.
- `docs/TODO.md` what is missing or to verify.
- `docs/EXTERNAL_DEPS.md` problems to report and pitfalls of zelazo and other dependencies, with workarounds.
