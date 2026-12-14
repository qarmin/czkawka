# krokiet

Primary desktop GUI built with Slint (GPL-3.0). UI in `ui/*.slint`; Rust wires callbacks and drives the Slint models. All scanning logic is in `czkawka_core`.

- Large result lists must use `ListView`, not `for` inside `ScrollView` (performance, see architecture doc).
- Callbacks are registered per area in `src/connect_*`-style modules; shared models live in `src/shared_models.rs`.
- Row selection: highlight (`focused`) and checkbox (`checked`) are separate states, and a click may only touch the rows that change (never clone or scan the whole list); see "Selection and large lists" in `docs/ARCHITECTURE.md`.
- Fluent strings: edit only `i18n/en/krokiet.ftl`.
- Slint `ModelRc::row_data(index)` with an index from a synchronous user callback: panic on `None`, never silently skip (details at the end of `docs/ARCHITECTURE.md`).
- Screenshots of every screen: `just screens`; end-to-end test: `just e2e`.

Read `docs/ARCHITECTURE.md` (source layout, scan data flow, data model, translations, settings) before larger changes. Workspace rules: `../CLAUDE.md`.
