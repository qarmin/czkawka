# cedinia

Cedinia is the touch frontend of Czkawka (Android and desktop) built on [zelazo](https://github.com/qarmin/zelazo). It is a member of the czkawka cargo workspace (shared `Cargo.lock`, `target/`, lints and profiles in the root `Cargo.toml`) and has its own `justfile`; build the APK with `cargo apk build -p cedinia`. It uses `czkawka_core` by path. Every gap found in zelazo goes to `docs/EXTERNAL_DEPS.md`.

Everything (code, comments, docs, commits) is in English. The root `CLAUDE.md` rules apply (no `[AI]` prefix for the owner, never edit `CHANGELOG.md`).

## Where things are

- `src/lib.rs` the `Cedinia` app (state, `Msg`, `update`, `view`), `src/views/` one module per screen, `src/keys.rs` node keys shared with the tests, `src/backend.rs` real scans and removal on `czkawka_core`, `src/mock.rs` made-up results, `src/options.rs` the per-tool choices, `src/store.rs` the directories and settings saved between runs, `src/dirs.rs` and `src/volumes.rs` the directory lists, the volumes and the system folder picker, `src/i18n.rs` the Fluent texts (files of `cedinia/i18n`, ids as constants from `build.rs`), `src/access.rs` the file access test of the info tab, `src/msg.rs` the messages, `src/compare.rs`, `src/diff.rs` and `src/views/compare.rs` the compare view of two pictures of a group (modes, difference picture), `src/disk.rs` the disk usage tree, `src/search.rs` the file search table (filtering and sorting run as `SearchJob`s on a worker, a generation counter drops superseded ones, the text waits 100 ms), `src/thumbs.rs` thumbnails of image rows (`src/thumb_cache.rs` the PNG cache on disk) (a `SharedAssets` store that `look::assets()` includes), `src/open.rs` opening a result file or its folder, `src/rename.rs` rename and share of one row, `src/scan.rs` building a request and starting scans, fixes and removals, `src/cli.rs` the desktop command line, `src/android.rs` the Android entry (`android_main`).
- Two sources of data (`Source`): real (default) and mock (`--mock`, `Cedinia::mock()`); the mock never touches the disk, so every button including delete is safe. Tests and pictures use the mock.
- Tools so far: duplicates, empty folders, empty files, big files, temporary files, similar images, broken files, bad extensions, bad names, similar videos (by their pictures or their sound, a setting), same music, EXIF remover (lists images with tags), disk usage (`src/disk.rs`: the tree of a scan, one folder at a time with a breadcrumb), file search (`src/search.rs`: the table of a scan, text filter and sort); bad names, bad extensions and EXIF remover also have a fix button (`Tool::fix`, `backend::fix`). The rest is in `docs/TODO.md`.

## How to work

- `just screens` (dark and light pictures of the mock into `tmp/screens`), `just run-mock`, `just shot --screen selected --tool 0` (picture into `tmp/screens`), `just lint-noformat` after each change, `just lint` before a commit, `just test`.
- `just android` (in the repository root or here): builds the APK for the connected phone, installs and starts it, follows the log (terminal and `tmp/logs/android/`), Ctrl-C stops the app on the phone. `just androidd` only starts it and saves a screenshot. Both use `misc/android_run.sh` (the repository root has `just android` as well); logs are in `tmp/logs/android/` of the repository root. `just check-android` is the quick cross build check.
- `just perf [--results N] [--tool SLUG]...` drives the mock with hundreds of thousands of generated results (`--results`, default 300 000, every tool) like a finger (wheel, flicks that glide, taps, selection sheet, compare, delete, bottom bar, File Search queries, Disk Usage folders) in the harness without a window and writes every step with its frame stages to `tmp/perf/<time>/steps.tsv` (`tmp/perf/last`), a summary (slowest phases first, `BASELINE=<dir>` adds the ratio to an earlier run) and a samply profile; `just perf-window` runs the same in the real phone sized window through its control socket (`scripts/perf_window.py`, frames of the real renderer in `capture/`; `--capture DIR` of the app records messages and frames). The shared parts live in zelazo: `zelazo::test::StepRecorder` and `tools/perf/` (window driver, summary, `perf.sh`). Add a step when a new slow interaction is found.
- `just profile` stage costs of the heavy interactions (release harness), `just touch-targets` lists pressable nodes under 44 px; `just android` builds with the feature `frame-log`: the phone logs `frames:` summaries and slow frames to logcat.

## Docs

- `docs/ARCHITECTURE.md` modules and data flow.
- `docs/DECISIONS.md` design decisions and open questions.
- `docs/TODO.md` what is missing or to verify.
- `docs/EXTERNAL_DEPS.md` problems to report and pitfalls of imagia, cargo-apk, winit and other dependencies, with workarounds.
