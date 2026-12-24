# czkawka_core

Shared scanning engine used by every frontend and by external consumers; no UI dependency. Each tool is a struct implementing `CommonData`, `Search` and `PrintResults`, configured by the frontend and run in a worker thread.

- Performance is a hard requirement: rayon, no needless allocations in hot paths, pure-Rust dependencies (native libs only behind optional features).
- Public API (`pub fn`/`pub struct`) gets short doc comments; internals stay terse.
- Progress goes over a crossbeam channel, cancellation via a shared `AtomicBool`.
- Adding a tool: new module under `src/tools/`, `ToolType` variant, `TOOLS_NUMBER` in `src/lib.rs`, frontends in cli/krokiet/cedinia.
- Cache versions (`CACHE_*_VERSION` in `src/common/cache.rs`) always share one value; when cached data changes meaning, set all of them to the same new value.
- Fluent strings: edit only `i18n/en/czkawka_core.ftl`.

Read `docs/ARCHITECTURE.md` (tool layout, traits, `CommonToolData`, `DirTraversal`, cache, rayon patterns) before changing shared code. Workspace rules: `../CLAUDE.md`.
