# Architecture

`krokiet_zelazo` is one zelazo application (`Krokiet: App`) plus `widgets/` (Krokiet's look on zelazo primitives).

- Elm loop: `Krokiet` state, `Msg`, `update`, `view` (`src/lib.rs`); `Msg` and the other shared values are in `src/types.rs`; one module per screen part (`left_panel`, `results`, `actions`, `bottom`, `settings*`, `popups`, `confirm` (with `confirm_actions`), `compare*`, `disk_usage` (with `disk_toolbar`, `disk_rings`), `about`, `diagnostic`, `help`).
- `logging` starts Krokiet's logger for the real window (see DECISIONS); everything else logs through the `log` macros.
- Big data stays cheap: `disk_cache` keeps the layouts of the Disk Usage chart between views, `disk_raster` paints the treemap boxes into one picture (only folder names are elements) and finds the box under the pointer, `reaper` is the one thread that drops big values (`Reaped`, `discard`) and `Handoff` moves a big message payload once, so the message log of the runtime never copies it.
- Data: `data.rs` (`Tool`, `Column`, `Row`), `samples.rs` (mock results), `backend/` (real scans and file actions through `czkawka_core`).
- A scan is a zelazo `Task::stream`: a worker thread runs the `czkawka_core` tool, sends progress messages and ends with the finished rows; `Stop` sets the tool's stop flag.
- Tests: `tests/*.rs` use the zelazo harness (no window), screenshots go through `--png`.
- Every tool has its own scan state (`Krokiet::scans`), so tools run at the same time; a tab shows its stage segments, and a finished tool that is not shown keeps its result in `results` and lights its tab (`unseen`) until it is opened.
- `backend/`: `request.rs` (what a scan needs, copied out of the settings: paths, size and extension fields, switches), one module per group of tools (`simple`, `groups`, `media`, `search`, `disk`) that turn a core tool into rows, a table (File Search) or a tree (Disk Usage), and `files.rs` (Delete, Trash, Move, Copy, links, Rename, Clean EXIF, Save, the choosers).
- File Search keeps the whole table of a scan in `FileSearchState`; the list is made again by the filter after each change of the query.
- The settings are `SettingsState`: switches (`options::Switch`), combo boxes (`Combo`) and text fields (`TextField`, also the numbers of the tool settings); a preset keeps all three except the general settings (see `DECISIONS.md`, Settings files).
