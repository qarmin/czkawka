# cedinia

Android-first (desktop secondary) Slint GUI for `czkawka_core`. Mirrors krokiet, adapted to touch: JNI file picker, runtime permissions, system insets. No `VideoOptimizer` (no FFmpeg on Android); `SimilarVideos` uses audio fingerprints only.

- Entry points: `src/lib.rs` (`android_main`), `src/app.rs` (desktop + shared `run_app_inner`).
- Settings live in Slint globals; `src/settings/mod.rs` converts them to/from JSON.
- Android-specific code (file picker, permissions, insets, logging) is described in the architecture doc; it cannot be run on desktop.
- Fluent strings: edit only `i18n/en/cedinia.ftl` (other languages come from Crowdin).
- Slint `ModelRc::row_data(index)` with an index from a synchronous user callback: panic on `None`, never silently skip (details at the end of `docs/ARCHITECTURE.md`).
- Lists must use `ListView`, not `for` inside `ScrollView` (performance, see architecture doc).

Read `docs/ARCHITECTURE.md` (source layout, scan data flow, Android code, differences from krokiet, dependencies) before larger changes. Workspace rules: `../CLAUDE.md`.
