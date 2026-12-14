# TODO

## Code comments

Open `TODO` / `FIXME` comments in the sources (resolve them, then remove the comment).

- `czkawka_cli/src/main.rs:682` - missing hardware encoder
- `czkawka_core/src/tools/duplicate/traits.rs:467` - check if is possible to save also data in header about size and name in SizeName mode - https://github.com/qarmin/czkawka/issues/1137
- `czkawka_core/src/tools/same_music/core.rs:48` allow to change this and move to parameters
- `czkawka_core/src/tools/same_music/core.rs:402` maybe add as option to check for empty titles?
- `czkawka_core/src/tools/similar_images/core.rs:424` - this filter move to into_par_iter above
- `czkawka_core/src/tools/similar_videos/core.rs:60` - in future, this may be configurable
- `czkawka_core/src/tools/video_optimizer/core/video_cropper.rs:406` - metadata are broken? Not proper?
- `czkawka_gui/src/connect_things/connect_button_compare.rs:250` this should be handled by disabling entirely check box
- `czkawka_gui/src/connect_things/connect_button_compare.rs:282` this should be handled by disabling entirely check box
- `czkawka_gui/src/connect_things/connect_button_compare.rs:400` use here threads,
- `czkawka_gui/src/connect_things/connect_button_delete.rs:17` add support for checking if really symlink doesn't point to correct directory/file
- `czkawka_gui/src/connect_things/connect_button_delete.rs:22` this maybe can be replaced, not sure if worth to clone everything
- `czkawka_gui/src/connect_things/connect_button_delete.rs:142` Hack, but not so ugly as before
- `czkawka_gui/src/connect_things/connect_button_delete.rs:177` Hack, but not so ugly as before
- `czkawka_gui/src/connect_things/connect_button_hardlink.rs:223` Hack, but not so ugly as before
- `czkawka_gui/src/connect_things/connect_button_hardlink.rs:353` Hack, but not so ugly as before
- `czkawka_gui/src/connect_things/connect_button_sort.rs:32` this needs to be handled a little different
- `czkawka_gui/src/connect_things/connect_popovers_select.rs:393` add red and green color to text
- `czkawka_gui/src/connect_things/connect_popovers_select.rs:429` Label should have const width, and rest should fill entry, but for now is 50%-50%
- `czkawka_gui/src/connect_things/connect_selection_of_directories.rs:221` Hack, but not so ugly as before
- `czkawka_gui/src/gui_structs/common_tree_view.rs:222` GTK 4 - https://github.com/gtk-rs/gtk4-rs/issues/1043
- `czkawka_gui/src/gui_structs/common_tree_view.rs:240` GTK 4, currently not works, connect_pressed shows previous thing - https://gitlab.gnome.org/GNOME/gtk/-/issues/4939
- `czkawka_gui/src/gui_structs/common_tree_view.rs:653` labels on {} are in testing stage, so we just ignore for now this warning until found better idea how to fix this
- `czkawka_gui/src/gui_structs/gui_about.rs:108` may not be stable enough between GTK versions
- `czkawka_gui/src/gui_structs/gui_main_notebook.rs:574` - too much data?
- `czkawka_gui/src/gui_structs/gui_upper_notebook.rs:233` - missing Excluded folders?
- `czkawka_gui/src/helpers/image_operations.rs:17` - verify if this needs to be executed for smaller items than requested size
- `czkawka_gui/src/opening_selecting_records.rs:18` add option to open files and folders from context menu activated by pressing ONCE with right mouse button
- `czkawka_gui/src/saving_loading.rs:844` - rust with some version shows this
- `czkawka_gui/src/saving_loading.rs:977` Maybe add popup dialog to confirm resetting
- `krokiet/src/connect_row_selection/checker.rs:20` - sad day for code readability, because slint not supports i64 - https://github.com/slint-ui/slint/issues/6589
- `krokiet/src/connect_select/mod.rs:28` optimize this, not sure if it is possible to not copy entire model to just select item
- `krokiet/src/file_actions/connect_move.rs:169` consider to use less buggy library
- `krokiet/src/main.rs:36` - at start this should be used, to be sure that rust models are in sync with slint models
- `krokiet/src/model_operations/mod.rs:15` - rust with some version shows this
- `krokiet/src/model_operations/mod.rs:122` Maybe collecting is a little useless, check if really needed
- `krokiet/src/model_operations/model_processor.rs:306` processing should be probably set in gui
- `krokiet/src/notification_manager.rs:73` - linux on error - https://github.com/hoodie/notify-rust/issues/218
- `krokiet/src/settings/mod.rs:387` - replace with
- `krokiet/src/settings/mod.rs:400` - replace with
- ... and 8 more, find them with `grep -rn 'TODO\|FIXME'`

## Verify

- Krokiet table: the first press on a column resize handle is ignored until another press hit the table (sort area or row); reproduced in `src/ui_tests.rs` (`warm_up_table`) and with xdotool, cause unknown
- Krokiet table: light theme, narrow columns (header shows "."), saving and restoring both width sets, migration of old per-preset sizes were not checked
- Krokiet parallel scans: code compiles and is only unit-tested by `cargo test`; run several tools at once in the GUI and check progress per tab, stopping one tab, the finished-tab highlight, summary and info text restored on tab switch, CPU and disk contention with big scans, settings changes during a scan, the Clean button of the cache popup disabled while a scan or action runs, cache saved through a `.tmp` file and rename

## File Search

- Verify: krokiet and cedinia File Search screens have been compiled and unit tested, but not checked visually (layout, long press selection on a touch device, context menu position).
- Verify: File Search on a scan of millions of entries (memory, filter and sort latency, selection of everything); compare with `cargo bench -p czkawka_core --bench file_search_benchmark`.
- CLI: a `file-search` subcommand (`--query`, `--regex`, `--category`) on top of `Filter`.
- Filter: glob mode (`*.jpg`) next to plain text and regex.
- Krokiet File Search: the Type column of the list is still text (it shows the category name), while the toggles above are icons; decide together with the list redesign.

## Python lints to fix gradually

These ruff rules are in the `ignore` list of `pyproject.toml` because they fire in code that predates the rule set. Fix the sites, then delete the line from the list (counts are from the time of adoption).

- `PLR2004` (magic-value-comparison): 14 sites
- `PTH123` (builtin-open): 13 sites
- `E501` (line-too-long): 11 sites
- `C901` (complex-structure): 8 sites
- `PLR0912` (too-many-branches): 7 sites
- `RUF001` (ambiguous-unicode-character-string): 6 sites
- `RUF002` (ambiguous-unicode-character-docstring): 6 sites
- `BLE001` (blind-except): 5 sites
- `EXE001` (shebang-not-executable): 5 sites
- `PERF401` (manual-list-comprehension): 5 sites
- `PLC0415` (import-outside-top-level): 5 sites
- `PLR0915` (too-many-statements): 5 sites
- `PTH118` (os-path-join): 5 sites
- `PLW1510` (subprocess-run-without-check): 4 sites
- `ARG001` (unused-function-argument): 3 sites
- `ERA001` (commented-out-code): 3 sites
- `FBT001` (boolean-type-hint-positional-argument): 3 sites
- `FBT002` (boolean-default-value-positional-argument): 3 sites
- `PGH003` (blanket-type-ignore): 3 sites
- `S603` (subprocess-without-shell-equals-true): 3 sites
- `S607` (start-process-with-partial-path): 3 sites
- `INP001` (implicit-namespace-package): 2 sites
- `PLW2901` (redefined-loop-name): 2 sites
- `PTH110` (os-path-exists): 2 sites
- `PTH119` (os-path-basename): 2 sites
- `RUF003` (ambiguous-unicode-character-comment): 2 sites
- `RUF005` (collection-literal-concatenation): 2 sites
- `SIM102` (collapsible-if): 2 sites
- `SIM108` (if-else-block-instead-of-if-exp): 2 sites
- `DTZ011` (call-date-today): 1 sites
- `EM102` (f-string-in-exception): 1 sites
- `F401` (unused-import): 1 sites
- `F841` (unused-variable): 1 sites
- `ICN001` (unconventional-import-alias): 1 sites
- `PERF402` (manual-list-copy): 1 sites
- `PLR0913` (too-many-arguments): 1 sites
- `PLR1722` (sys-exit-alias): 1 sites
- `PTH100` (os-path-abspath): 1 sites
- `PTH103` (os-makedirs): 1 sites
- `PTH120` (os-path-dirname): 1 sites
- `RET504` (unnecessary-assign): 1 sites
- `RUF059` (unused-unpacked-variable): 1 sites
- `SIM115` (open-file-with-context-handler): 1 sites
- `TRY003` (raise-vanilla-args): 1 sites
- `TRY300` (try-consider-else): 1 sites
- `UP022` (replace-stdout-stderr): 1 sites
