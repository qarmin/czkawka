# TODO

## Verify

- Krokiet table: the first press on a column resize handle is ignored until another press hit the table (sort area or row); reproduced in `src/ui_tests.rs` (`warm_up_table`) and with xdotool, cause unknown
- Krokiet table: light theme, narrow columns (header shows "."), saving and restoring both width sets, migration of old per-preset sizes were not checked
- Krokiet parallel scans: code compiles and is only unit-tested by `cargo test`; run several tools at once in the GUI and check progress per tab, stopping one tab, the finished-tab highlight, summary and info text restored on tab switch, CPU and disk contention with big scans, settings changes during a scan, the Clean button of the cache popup disabled while a scan or action runs, cache saved through a `.tmp` file and rename

- Bundled CJK font (`bundled_cjk_font`): checked only in Krokiet on Xvfb (zh-CN, zh-TW, ja, ko look right, no font installed); the zelazo apps (`krokiet_zelazo`, Cedinia) compile but were not run with it, and the Android build was not compiled at all. The zelazo `font_bytes` API has no per language Han variant order (the first family of the collection wins), so Japanese and Chinese may share shapes there. The Slint API is `unstable`, so a Slint update can break `krokiet/src/bundled_font.rs`.

## File Search

- Verify: krokiet and cedinia File Search screens have been compiled and unit tested, but not checked visually (layout, long press selection on a touch device, context menu position).
- Verify: File Search on a scan of millions of entries (memory, filter and sort latency, selection of everything); compare with `cargo bench -p czkawka_core --bench file_search_benchmark`.
- CLI: a `file-search` subcommand (`--query`, `--regex`, `--category`) on top of `Filter`.
- Filter: glob mode (`*.jpg`) next to plain text and regex.
- Krokiet File Search: the Type column of the list is still text (it shows the category name), while the toggles above are icons; decide together with the list redesign.

