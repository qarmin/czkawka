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
│   ├-- connect_external_programs.rs  # Open with button: settings, shortcuts, starting a program
│   ├-- external_program_command.rs  # Splits the command line of a program, fills %1, %2 and %*
│   ├-- external_program_files.rs    # Picks two or all highlighted files for each program
│   ├-- external_program_picker.rs   # File picker of Browse, on Windows it also reads the arguments of a .lnk shortcut
│   ├-- external_program_shortcuts.rs # Gives digits to programs without a chosen shortcut, finds conflicts
│   ├-- shortcut.rs                 # Key with modifiers; keeps the last pressed one in GuiState (winit event hook)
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
│       ├-- mod.rs                    # Load/save JSON settings (preset list)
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
    │   ├-- shortcut_text.slint       # Shortcut with a drawn Shift and long key names in two rows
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

The number of presets is not fixed: `preset_names` in `config_general.json` lists them and the position of a preset is also the number of its file. The last entry is always the reserved preset used by the command line mode ("CLI Folders"). New, Duplicate and Delete (`settings/preset_list.rs`) insert before or remove from the list and shift the files (`open_slot`, `close_slot`), so the reserved file keeps being the last one. There is at least one regular preset and at most `MAX_REGULAR_PRESETS`; older configurations with 10 presets plus the reserved one load unchanged.

The GUI holds the working copy of the active preset; the preset file is written by the Save button and on exit. `settings/preset_state.rs` keeps a `SettingsCustom` snapshot of the state last saved or loaded and, while the settings popup is open, a timer compares it with the current state (`Settings.preset_dirty`); `settings/changes.rs` also compares it field by field into `Settings.changed` (`ChangedRows`), which draws a dot next to every changed row, section and the preset name in the settings window. A modified preset shows an unsaved marker in the popup title and the preset combo box is disabled until the changes are saved (Save) or discarded (Load); `changed_settings_preset` also refuses the switch on the Rust side.

### Scan scope (folders and filters per tool)

Folders, excluded items, allowed and excluded extensions and the minimum and maximum size are the scan scope. The values live in named, global scan scope sets (`folder_sets` in `config_general.json`, type `FolderSet`); the global default set (`default_folder_set` in `config_general.json`) is what every tool uses unless it picks its own set (`ToolScopeOverride::set`, a fixed name that does not follow later default changes) or overrides single fields (`tool_scopes` in the preset file, keyed by tool, each field optional; absent means linked). Each field of a tool is in one of three states (`ScopeState`): linked to its set (grey chip), at the built-in default of the tool (olive chip) or changed (orange chip). `tool_defaults_for_key` in `settings/scope.rs` holds the defaults: disk usage and file search start with an empty excluded items list instead of the one of the set, which replaces the old "ignore excluded items" checkboxes. Reset brings a tool back to its defaults, not to its set.

The GUI properties (`Settings.included_paths_model`, `Settings.excluded_items`, ...) always hold what the **active tool** uses, so scans and the folder lists need no special handling. `settings/scope.rs` keeps the sets, the set of the preset and the overrides in a thread-local store: on a tab change it flushes the GUI values into the store (own fields to the override, linked fields to the set the tool uses, so editing a linked value edits the shared set) and loads the values of the new tool. `collect_preset_settings` is what gets written to the preset file (the resolved values of the set are written too so the CLI keeps working, but `without_set_values` removes them from the unsaved comparison because the sets are global), while `collect_settings` returns the effective values of the active tool (used by scans). The pure logic is in `settings/scope_model.rs`. The separator between the included and excluded folder lists holds the link button (orange when the tool differs from its defaults, tooltip with the changed fields) and, in that case, the reset button; the link button opens `popups/popup_scan_scope.slint`.

The popup has a set row on top with an Override toggle like the other rows (off: the combobox shows the default set and is disabled) with Save as new set (stores the effective values of the tool as a new set, points the tool to it and resets its field overrides to the tool defaults), and then one row per field; a field that is linked is read-only there, the folders are edited as text (one path per line, `ref:` marks a reference folder, `settings/folder_text.rs`). The Search section of the settings window shows and edits the set picked in its combobox (`ScopeStore::viewed_set`, display only, changes nothing in the running app until Set as default) through the `Settings.preset_*` mirror properties and `scope_preset_edited` / `scope_preset_folders_edited`, and shows Reset next to every value that differs from the factory values (`ScopeValues::default`). Fields a tool does not use are disabled (`field_applies` in `settings/scope.rs`: empty folders, temporary files, disk usage and file search ignore extensions and sizes, big files and empty files ignore the sizes) and are not counted in the status.

`settings/folder_sets.rs` holds the set actions: New and Duplicate (Search section), Rename, Delete, Set as default. There is always a default set (`ScopeStore::normalize` creates `Default` from the factory values and repairs dangling references); it cannot be deleted, but another set can be made the default first. Deleting a set shows which presets and tools use it (`ScopeStore::users_of`) and moves them to the default set. A preset file without a set or CLI folders (`folders_from_cli`) is imported as the `Imported` set, or as the default set when the values match it. New presets start with the default set. The Search section also lists the tools that have an own scan scope as icons (`Settings.tools_with_own`). The default preset (`default_preset` in `config_general.json`, `Settings.default_preset_idx`) is chosen explicitly with Set as default in the General section and is loaded at startup. Popups call `ok_clicked` before closing themselves (closing first dropped the callback of nested popups), and `PopupBase` binds the OK button with a one-way `enabled` (a two-way binding left it disabled).
`StringComboBoxItems::regenerate_items()` builds all combo box option arrays
from Rust enums; used both for settings serialization and UI initialization.

---

## UI tests (`src/ui_tests.rs`)

Headless tests on the Slint testing backend (`just test-ui`, needs `SLINT_EMIT_DEBUG_INFO=1`, the recipe sets it). Elements are found by Slint id (`ElementHandle::find_by_element_id(app, "TableHeader::resize-handle")`, ids use hyphens), pointer input is simulated with `click` / `drag`, assertions read the `Settings` global. No display or screenshots needed. Give elements an id when a new test needs to reach them. The testing backend has no winit events, so a test of shortcuts sets `GuiState.pressed_shortcut` before it dispatches a key. Scenarios of the Open with button are in `src/ui_tests/external_programs.rs`.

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
