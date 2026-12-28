# TODO

## Verify

- Krokiet parallel scans: code compiles and is only unit-tested by `cargo test`; run several tools at once in the GUI and check progress per tab, stopping one tab, the finished-tab highlight, summary and info text restored on tab switch, CPU and disk contention with big scans, settings changes during a scan, the Clean button of the cache popup disabled while a scan or action runs, cache saved through a `.tmp` file and rename

- Bundled CJK font (`bundled_cjk_font`): Krokiet and Cedinia compile with it but were not run with it, and the Android build was not compiled at all. The zelazo `font_bytes` API has no per language Han variant order, so Japanese and Chinese may share shapes.
- Krokiet scan scope sets and presets: checked by hand in the GUI under Xvfb only (delete preset, new set, delete set warning, scope window with overrides); not checked: Duplicate and Rename of a set, folders text editing with `ref:`, Save as new set, Set as default changing tools that follow it, CLI folders (the `Imported` set), loading a preset file written before the sets existed, light theme, the narrow window
- Krokiet help text for scan scope and presets was written, not reviewed in the Help window

## File Search

- Verify: krokiet and cedinia File Search screens have been compiled and unit tested, but not checked visually (layout, long press selection on a touch device, context menu position).
- Verify: File Search on a scan of millions of entries (memory, filter and sort latency, selection of everything); compare with `cargo bench -p czkawka_core --bench file_search_benchmark`.
- CLI: a `file-search` subcommand (`--query`, `--regex`, `--category`) on top of `Filter`.
- Filter: glob mode (`*.jpg`) next to plain text and regex.
- Krokiet File Search: the Type column of the list is still text (it shows the category name), while the toggles above are icons; decide together with the list redesign.

## Removing Symphonia, rodio

- Tests of Video Optimizer, Similar Videos and Same Music in Krokiet (`krokiet/tests/real_backend.rs`) were removed with ffmpeg that made their media; bring them back with small fixture files.
