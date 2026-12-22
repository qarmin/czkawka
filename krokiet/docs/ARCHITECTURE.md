# krokiet - Architecture

## Overview

Primary desktop GUI. Built with [Slint](https://slint.dev/) (GPL-3.0). The UI
is declared in `ui/*.slint`; Rust wires all callbacks and drives the Slint data
models. All scanning logic lives in `czkawka_core`.

---

## Source Layout

```
krokiet/
├-- build.rs                          # slint_build::compile("ui/main_window.slint")
├-- src/
│   ├-- main.rs                       # Entry point: load settings, create MainWindow,
│   │                                  #   wire all callbacks, run event loop
│   ├-- shared_models.rs              # SharedModels - Arc<Mutex<...>> of all tool results
│   ├-- common.rs                     # Column index enums (IntDataDuplicateFiles, ...)
│   │                                  #   and sort index helpers
│   ├-- localizer_krokiet.rs          # flk! macro, LANGUAGE_LOADER_KROKIET
│   ├-- set_initial_gui_info.rs       # Asserts Slint combo lists == Rust enums
│   ├-- set_initial_scroll_list_data_indexes.rs
│   ├-- simpler_model.rs              # Minimal serializable row struct for threading
│   ├-- audio_player.rs               # Play sound on scan completion
│   ├-- notification_manager.rs       # Desktop notifications
│   ├-- create_calculate_task_size.rs # Background total-size calculator
│   ├-- clear_outdated_video_thumbnails.rs
│   ├-- connect_scan.rs               # Routes scan to per-tool functions
│   ├-- connect_scan/                 # One file per tool (duplicate.rs, ...)
│   ├-- disk_usage/                   # Disk usage chart: view.rs (state, render worker, callbacks),
│   │                                  #   render.rs (CPU rasterizer), describe.rs (tooltip/selection text),
│   │                                  #   tree_view.rs (expandable list next to the rings),
│   │                                  #   actions.rs (open/copy/trash stub)
│   ├-- file_search/                  # File Search: mod.rs (view, callbacks), model.rs (lazy slint::Model + selection),
│   │                                  #   worker.rs (debounced filter/sort thread), actions.rs (open, copy path, delete)
│   ├-- connect_progress_receiver.rs  # Receives ProgressData of delete/move/... actions → updates UI bar
│   ├-- connect_row_selection/        # Row checkbox logic, group handling
│   │   ├-- mod.rs
│   │   ├-- checker.rs
│   │   ├-- clipboard.rs
│   │   ├-- context_menu.rs
│   │   ├-- opener.rs
│   │   └-- selection.rs
│   ├-- connect_column_drag.rs        # Column divider drag math (base widths + total delta + Ctrl + locked columns)
│   ├-- connect_sort.rs               # Column-header sort (string + int indices)
│   ├-- connect_translation.rs        # LANGUAGE_LIST, change_language(), translate_items()
│   ├-- connect_compare.rs            # Image comparison overlay
│   ├-- connect_show_preview.rs       # File preview / thumbnail
│   ├-- connect_open.rs               # Open file/folder in system app
│   ├-- connect_external_programs.rs  # Open with button: picks two files from highlighted rows, matches and starts a program
│   ├-- connect_save.rs               # Export results via PrintResults
│   ├-- connect_show_confirmation.rs  # Confirmation popup before destructive action
│   ├-- connect_directories_changes.rs
│   ├-- connect_clean_cache.rs
│   ├-- connect_tab_changed.rs
│   ├-- connect_stop.rs               # Stops the scan of one tab (per-scan stop flag) or the running delete/move/... action
│   ├-- connect_rfd.rs                # File picker (rfd)
│   ├-- connect_select/
│   │   ├-- mod.rs
│   │   └-- custom_select.rs          # Advanced filter popup
│   ├-- file_actions/
│   │   ├-- connect_delete.rs
│   │   ├-- connect_move.rs
│   │   ├-- connect_rename.rs
│   │   ├-- connect_hardlink.rs
│   │   ├-- connect_symlink.rs
│   │   ├-- connect_optimize_video.rs
│   │   └-- connect_clean_exif.rs
│   ├-- model_operations/
│   │   ├-- mod.rs                    # Slint model ↔ thread-safe model conversion
│   │   └-- model_processor.rs        # Parallel item processing framework
│   └-- settings/
│       ├-- mod.rs                    # Load/save JSON settings (11 presets)
│       ├-- model.rs                  # BasicSettings, SettingsCustom structs
│       ├-- external_programs.rs      # Programs of the Open with button (global, in BasicSettings)
│       └-- combo_box.rs              # StringComboBoxItems + regenerate_items()
└-- ui/
    ├-- main_window.slint             # Root component; imports everything; exports globals
    ├-- globals/
    │   ├-- common.slint              # Enums + structs: ActiveTab, SingleMainListModel, ...
    │   ├-- gui_state.slint           # Global GuiState (transient runtime state)
    │   ├-- settings.slint            # Global Settings (persisted)
    │   ├-- translations.slint        # Global Translations (all UI strings)
    │   ├-- callabler.slint           # Global Callabler (all Rust to UI callbacks)
    │   ├-- disk_usage_state.slint    # Global DiskUsageState (its options are saved per preset)
    │   ├-- file_search_state.slint   # Global FileSearchState (rows, category toggles, filter options)
    │   ├-- fonts.slint               # FontSizes global
    │   ├-- color_palette.slint       # Dark-theme color definitions
    │   └-- text_size.slint
    ├-- screens/
    │   ├-- left_side_panel.slint     # Tool selector + tool settings sub-panel
    │   ├-- main_lists.slint          # Results table (bound to model)
    │   ├-- action_buttons.slint      # Scan / Stop / Select / Delete / ... buttons
    │   ├-- bottom_panel.slint        # Progress bar + error text + status
    │   ├-- progress.slint            # Real-time scan progress widget
    │   ├-- image_compare.slint       # Side-by-side image diff overlay
    │   ├-- settings_list.slint       # Settings form (category list + content), shown in popups/popup_settings.slint
    │   ├-- external_programs_settings.slint # External programs category of the settings form
    │   ├-- tool_settings.slint       # Per-tool options (hash alg, threshold, ...)
    │   ├-- disk_usage.slint          # Disk usage screen: mode buttons, chart image, context menu
    │   ├-- file_search.slint         # File Search screen: filter field, category toggles, sortable list
    │   ├-- about.slint                # About tab
    │   └-- included_paths.slint
    ├-- components/
    │   ├-- preview.slint             # File preview / thumbnail side panel
    │   ├-- selectable_tree_view.slint # Custom tree widget for path lists
    │   ├-- table_header.slint        # Header row of the result tables: column widths, resize, lock, sort requests (shared)
    │   ├-- file_search_table.slint   # File Search list on the lazy FileSearchState rows, same behaviour as the tree widget
    │   ├-- disk_usage_tree.slint     # Expandable directory list shown next to the disk usage rings
    │   ├-- context_menu_parts.slint  # Frame, divider and metrics shared by the right-click menus
    │   ├-- hint_text.slint
    │   ├-- popup_base.slint
    │   ├-- popup_centered_text.slint
    │   └-- popup_context_menu.slint
    └-- popups/                       # 18 modal dialogs: popup_delete, popup_save,
                                       #   popup_optimize, popup_crop_video,
                                       #   popup_custom_select, popup_rename_*, ...
```

---

## Slint Performance: ListView vs. for-in / ScrollView

When displaying more than a few dozen items, **always use `ListView`** (from
`std-widgets.slint`)
rather than a bare `ScrollView` / `for` loop inside a `VerticalLayout`.

```slint
// SLOW - instantiates every item upfront, O(n) per frame
ScrollView {
    VerticalLayout {
        for item in model : Row { ... }
    }
}

// SLOW - same as above
VerticalLayout {
    for item in model : Row { ... }
}

// FAST - virtual scroll via Flickable's Repeater optimization
ListView {
    for item in model : Row { ... }
}
```

`ListView` uses Slint's Repeater-inside-Flickable
optimization: only visible rows (plus a small buffer) are instantiated at any
given time.  With a plain `ScrollView` + `VerticalLayout`, all N items are
created and visited on every frame.

Reference: Slint issue [#11021](https://github.com/slint-ui/slint/issues/11021).

---

## Selection and large lists: how not to make a click expensive

A click on a row must cost time proportional to the rows that change, never to the size of the list. Everything below is how the existing tools do it and what File Search (`src/file_search/`) copies.

- **Two separate states per row.** `focused` (the highlight made by click, Shift+click, Ctrl+click, Ctrl+A and arrows) and `checked` (the checkbox; Space flips it for every highlighted row, the Select popup and all actions work on it). They are never the same flag. Clicking a row must not change a checkbox and ticking a checkbox must not move the highlight.
- **Highlight bookkeeping (`connect_row_selection/selection.rs`, `file_search/focus.rs`).** The positions of highlighted rows are kept in a list while there are at most `SELECTED_ROWS_LIMIT` (1000) of them, so a plain click clears exactly those rows with `set_row_data` one by one. Above the limit the list is dropped (`exceeded_limit`) and the whole model is replaced once, which is faster than touching thousands of rows. A counter of highlighted rows is always exact.
- **Counters are incremental.** The number of checked rows (`change_number_of_enabled_items`, `FileSearchModel::summary`) changes by the delta of the action. Never count by scanning the list or summing sizes in a click handler. A full recount is allowed only when the whole list changes (new filter, sort, Select popup).
- **Big lazy models (`FileSearchModel`).** A `slint::Model` that builds rows in `row_data` keeps its per-entry state (`checked`) in one `Vec<bool>` and never clones it. After a change notify only the rows that changed with `ModelNotify::row_changed`; use `ModelNotify::reset` once for a whole-list change (Ctrl+A, invert, more than the limit). Notifying re-reads rows, so release every `RefCell` borrow first.
- **Do not diff before and after.** Cloning a per-entry vector and comparing it with the new one to find the changed rows is O(table) per click (it cost several percent of CPU on an idle click with a few million entries). Collect the changed rows while making the change.
- **Heavy work stays off the click path.** Filtering and sorting run on the worker thread (`worker.rs`) with a generation counter, the UI thread only swaps the index list (`set_indices`) and recounts once.
- **ListView only.** Rows of a long list are created for the visible part only (see the section above); every cell of a row reads shared geometry (`TableHeader.cw`, `xs`) instead of computing it.
- **Shared table header.** `TableHeader` (resize, Ctrl-resize, lock with the middle button, sort request, fill mode) is used by `SelectableTableView` and `FileSearchTable`; new tables use it too instead of copying the column math.

---

## SharedModels (`src/shared_models.rs`)

```rust
pub struct SharedModels {
    pub shared_duplication_state:       Option<DuplicateFinder>,
    pub shared_empty_folders_state:     Option<EmptyFolder>,
    // ... one field per tool (14 total)
}
```

Created once in `main.rs` as `Arc<Mutex<SharedModels>>`, cloned and passed to
every callback that needs scan results (preview, compare, save, delete, ...).

Worker threads lock exclusively to **write** results after a scan finishes.
UI callbacks lock briefly to **read** results for previews / exports.

`VideoOptimizer` is one of the 14 tools but doesn't fit the scan/select/delete
shape of the others: it has its own `connect_scan/video_optimizer.rs` entry
point plus a dedicated `file_actions/connect_optimize_video.rs` action, and
two popups (`popup_optimize.slint` for transcode options,
`popup_crop_video.slint` for crop-region preview) instead of reusing the
generic delete/save popups.

---

## Scan Data Flow

```
1. User clicks Scan → on_scan_starting(active_tab)
2. connect_scan.rs: collect_settings() → ScanData → route to scan_<tool>()
3. scan_<tool>(): spawn worker thread
       → create and configure tool struct
       → tool.search(stop_flag, progress_sender)
       → store tool in shared_models.lock()
       → populate Slint VecModel<SingleMainListModel>
       → app.upgrade_in_event_loop(|app| app.set_<tool>_model(model))
4. UI re-renders with new model
```

Scans of different tools run in parallel, one per tab. Every scan gets its own progress channel, stop flag (`ScanSessions`) and scan id. `connect_scan/tab_state.rs` keeps a `TabScan` row per tool in `GuiState.tab_scans` (same order as `tools_model`), mirrors the open tab into `GuiState.active_scan` and stores the summary and info text of each tab, which are restored on tab switch. Progress messages of an older scan of the same tab are dropped by the scan id. The Scan and Stop buttons, the progress bar and `scanning` follow the open tab only. Each tool writes its own cache files (saved through a `.tmp` file and rename), the shared cleaning timestamps file is guarded by a lock in core, and cleaning the cache is disabled while any scan or action runs. Delete/move/... actions still use the single shared progress channel and stop flag and block the Scan button while they run.

---

## Slint Data Model

```rust
// ui/common.slint
export struct SingleMainListModel {
    checked: bool,           // row selected by user
    header_row: bool,        // group header
    filled_header_row: bool, // header with formatted summary
    focused_row: bool,      // UI highlight
    val_str: [string],       // text columns
    val_int: [int],          // numeric columns (raw values for sorting)
}
```

Column indices are constants in `src/common.rs`:

```rust
pub enum StrDataDuplicateFiles { Size, Name, Path, ModificationDate }
pub enum IntDataDuplicateFiles { ModificationDatePart1, ModificationDatePart2,
                                  SizePart1, SizePart2 }
```

Slint cannot store `i64`, so dates and file sizes are split into two `i32` fields.

---

## Translation System

Slint has no native Fluent support. Workaround:
1. All UI text is bound to properties in the `Translations` global
   (`ui/translations.slint`), not hardcoded in `.slint`.
2. `translate_items()` in `connect_translation.rs` (~440 lines, file is ~750 lines total)
   sets every property via `flk!("key")` after language changes.
3. Language list defined as `LANGUAGE_LIST: &[Language]` in
   `connect_translation.rs`.
4. Hardcoded combo-box lists in `.slint` files (e.g. `Settings.languages_list`)
   are verified at startup against Rust enums via `assert_eq!` in
   `set_initial_gui_info.rs` (workaround for [slint#7632](https://github.com/slint-ui/slint/issues/7632)).

---

## Settings (`src/settings/`)

Two-tier JSON system:

| File | Content |
|------|---------|
| `~/.config/krokiet/config_general.json` | `BasicSettings` - default preset index, preset names, theme, window size |
| `~/.config/krokiet/config_preset_N.json` | `SettingsCustom` - paths, extensions, tool parameters |

(`directories-next` resolves the config dir from the lowercased app name only - the
qualifier/organization passed to `set_config_cache_path` are ignored on Linux.)

Column widths are global (`BasicSettings`), not per preset (`column_locked` also keeps which columns are locked to their pixel width in fill mode): `column_sizes_fixed` (px, used when `fill_column_widths` is off) and `column_sizes_fill` (weights, used when it is on) are both always saved, so switching the mode loses nothing. Tables and defaults live in `src/settings/column_sizes.rs`. Old per-preset `column_sizes` are read once as the fixed set and never written again.

11 preset slots (indices 0-10). Slot 10 is reserved for CLI-mode overrides.
`StringComboBoxItems::regenerate_items()` builds all combo box option arrays
from Rust enums; used both for settings serialization and UI initialization.

---

## UI tests (`src/ui_tests.rs`)

Headless tests on the Slint testing backend (`just test-ui`, needs `SLINT_EMIT_DEBUG_INFO=1`, the recipe sets it). Elements are found by Slint id (`ElementHandle::find_by_element_id(app, "TableHeader::resize-handle")`, ids use hyphens), pointer input is simulated with `click` / `drag`, assertions read the `Settings` global. No display or screenshots needed. Give elements an id when a new test needs to reach them.

---

## Callback Registration Pattern

```rust
let weak = app.as_weak();
app.global::<Callabler>().on_some_action(move || {
    let app = weak.upgrade().expect("MainWindow dropped while callback is still live");
    // use app ...
});
```

`expect()` is correct here: if the window is gone, no callback should fire.
Cross-thread updates use `weak.upgrade_in_event_loop(|app| { ... })`.

---

## Key Dependencies

| Crate | Purpose |
|-------|---------|
| `slint` 1.15 | UI framework (GPL-3.0) |
| `czkawka_core` | Scanning engine |
| `i18n-embed` + `rust-embed` | Fluent translations |
| `crossbeam-channel` | Progress + result channels |
| `rayon` | Parallel result sorting |
| `serde_json` | Settings persistence |
| `image` | Thumbnail loading |
| `rfd` 0.17 | File picker (xdg-portal backend) |
| `notify-rust` | Desktop notifications |
| `rodio` | Scan-complete sound (optional `audio` feature) |
| `fontique` | Font discovery (dlopen, avoids C dep) |

### Optional features

- `audio` - scan-complete sound via `rodio`
- Renderer features: `winit_femtovg` (default), `winit_software` (default),
  `femtovg_wgpu`, `vello` - select GPU backend at compile time. Without `SLINT_BACKEND`, `src/renderer_selection.rs`
  tries them in the order femtovg, femtovg-wgpu, vello, software and restarts the process with the next one on failure
- `xdg_portal_trash` - forwarded to `czkawka_core`

### Build

`build.rs` compiles `ui/main_window.slint` with style `fluent-dark` (overridable
via `SLINT_STYLE` env var).


---

## Slint model `row_data()` - panic, don't silently no-op

`ModelRc::row_data(index)` returns `Option<T>`. When `index` comes from a synchronous,
user-triggered callback (the index was just produced by the model that owns it - a click handler,
a toggle, a rename), an out-of-bounds result means the index and the model have already gone out
of sync with each other - a programmer error, not a legitimate race. Panic loudly instead of
swallowing it with `if let Some(...) = ... { }` or `let Some(...) = ... else { return };`: a silent
no-op there hides the desync and risks corrupting whatever state depends on that row.

```rust
let mut entry = model
    .row_data(index)
    .unwrap_or_else(|| panic!("toggle_row: index {index} out of bounds (row_count={})", model.row_count()));
```

Two situations remain legitimate `if let Some(...)` / silent-skip:
- The index comes from a `0..model.row_count()` loop bound - it cannot be out of range by
  construction.
- The lookup happens inside a background/timer task that is already guarded by an explicit
  staleness check (e.g. a generation/scan-id comparison) - the data may legitimately be gone
  because the user navigated away mid-flight; that is a real race, not a bug.
