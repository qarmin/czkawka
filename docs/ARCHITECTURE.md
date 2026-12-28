# Architecture

## Workspace Structure

```
czkawka/
├-- czkawka_core/   # Scanning logic - shared library used by all frontends
├-- czkawka_cli/    # Command-line interface
├-- krokiet/        # Primary desktop GUI - zelazo-based
├-- cedinia/        # Android / mobile GUI - zelazo-based
└-- misc/           # Scripts: AI translation, validation, benchmarks, CI helpers
```

Cargo workspace resolver v3, minimum Rust 1.99.0, edition 2024 throughout. The minimum Rust version tracks the latest `rustc` in Debian Sid (https://packages.debian.org/sid/rustc); raise `rust-version` and the CI toolchain when Sid moves ahead.

---

## czkawka_core

The shared scanning engine. Every frontend depends on it; it has no UI dependency.

**Key modules:**
- `common/` - `CommonToolData` (settings, stop-flag, progress sender), `DirTraversal`, cache,
  extension filtering, path helpers, progress types.
- `tools/` - One sub-module per scanning tool:
  `duplicate`, `empty_folder`, `empty_files`, `big_file`, `similar_images`, `similar_videos`,
  `same_music`, `broken_files`, `bad_extensions`, `bad_names`, `invalid_symlinks`, `temporary`,
  `exif_remover`, `video_optimizer`.
- `localizer_core.rs` - Fluent translation loader for Rust-side messages.

Each tool implements the `CommonData` trait (shared settings access) and `PrintResults` (CSV/JSON
export). The tool struct is constructed, configured, then its `find_*()` method is called in a
worker thread. Progress is reported over a `crossbeam` channel; a stop `AtomicBool` is polled to
support cancellation.

---

## krokiet

The primary desktop GUI, built on zelazo (pure Rust, Elm-style: state, `Msg`, `update`, `view`), MIT licensed. The window draws with wgpu or glow (both compiled by default, chosen at run time, `ZELAZO_RENDERER` forces one; the CPU renderer is the last resort). `widgets/` (`krokiet_widgets`) has Krokiet's look on zelazo primitives and the translations. Modules, data flow and tests: `krokiet/docs/ARCHITECTURE.md`.

**Translation:** Fluent files in `krokiet/i18n/<lang-code>/krokiet.ftl`, embedded by `krokiet/widgets/src/i18n.rs` (texts are looked up by their English wording).

---

## cedinia

The Android (and secondary desktop) GUI, built on zelazo. It is a member of the czkawka cargo workspace (the APK is built with `cargo apk build -p cedinia`); `czkawka_core` is used by path. Compiled as `cdylib` for Android and as a binary for the desktop. Modules, entry points and decisions: `cedinia/docs/ARCHITECTURE.md`.

**Differences from Krokiet:**
- Has `SimilarVideos` (audio-fingerprint matching only, via `rusty-chromaprint`), but not `VideoOptimizer` - ffmpeg-based transcoding/crop-detection is not available on Android.
- Touch-optimised UI: momentum-scroll views, bottom sheets, FAB.

**Translation:** Fluent files in `cedinia/i18n/<lang-code>/cedinia.ftl`, embedded by `cedinia/src/i18n.rs`.

---

## czkawka_cli

Thin wrapper around `czkawka_core`. Uses `clap` (derive API) for argument parsing and `indicatif`
for progress bars. No GUI code. Results printed via the tool's `PrintResults` trait.

---

## misc/

**Translation tooling** (`ai_translate/`):
- `translate.py` - AI-powered batch translation into all supported languages.
- `validate_translations.py` - Checks placeholder consistency across translations.
  Pass `--fix` to automatically remove invalid entries.

**Dead-code detection** (run by `run_checks.sh`, see `just fix` above):
- `find_unused_fluent_translations.py` - Unused
  translation keys.

**Packaging / release:**
- `gen_cedinia_licenses.py` - Generates `THIRD_PARTY_LICENSES.txt` from Cargo metadata.
- `gen_android_icons.py` - Generates cedinia's Android adaptive-icon assets from an SVG logo.
- `simplify_and_minify_svg.py` - Minifies SVG icons via Inkscape.
- `flathub.sh` - Generates Flatpak cargo-sources metadata for the Flathub manifest.
- `add_icon_exe/` - Cargo helper crate that embeds the `.ico` into Windows binaries at build time.
- `docker/` - `Dockerfile` for containerized builds.
- `nix/` - Nix flake (`flake.nix`, `packages.nix`) for Nix-based builds.
- `install_scripts/` - `install_linux.sh`, `install_macos.sh`, `install_windows.bat` end-user
  installers.

**Dev utilities:**
- `remove_comments.py` - Strips comments from source files (one-off cleanup tool).
- `compare_files.sh` - Diffs MD5 hashes of CI build artifacts across runs to check determinism.
- `run_checks.sh` - Runs all the dead-code detection scripts above; invoked by `just fix`.

**Benchmarks** (standalone Cargo crates):
- `test_image_perf/`, `test_read_perf/` - Microbenchmarks for image hashing / file reading.
- `test_compilation_speed_size/` - Tracks build time and binary size across changes.

---
