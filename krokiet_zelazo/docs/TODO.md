# TODO

## Port

- Video Optimizer transcode and crop are covered by tests with a short ffmpeg generated video (skipped when ffmpeg is missing); other tools' scans only run on small test directories. Disk Usage and File Search read the content detection combo.
- Table: a drag of a separator is computed from the widths captured when the button went down and the whole movement since (`widgets::table_drag`), as in Krokiet: a plain drag changes the dragged column and its right neighbour, Ctrl squeezes the unlocked columns on the other side (Ctrl is read when the button goes down, zelazo gives no later modifiers); a middle click on a title locks the column at the width it shows without changing any other column; fill mode scales the unlocked columns by their widths as weights, locking is a middle click as in Krokiet.
- Notifications and the sound are zelazo tasks (`notify-send`, `canberra-gtk-play`, `paplay`, `pw-play`; none present: silence). The thread count applies once per process (the global pool is built once).
- Optimize uses the codec, quality, hardware encoder, noise reduction, size and fps limits and custom command of the tool settings; the crop mode re-encodes with the chosen codec and quality when Re-encode is checked. Clean EXIF removes every tag the scan lists. Delete, Trash, Open, Move and Copy (system chooser through `zelazo::app::FileDialog`, zenity or kdialog; folders only inside one file system), Hardlink, Softlink and Rename of Bad Extensions and Bad Names work (Rename takes the first extension of the group, `backend/files.rs`).
- Settings Cache page: in the real mode the three size lines are read from the real cache folder when the page is opened (`src/cache_info.rs`, Krokiet's counting rules) and the two open buttons open the real config and cache folders; the mock keeps sample lines. Clean outdated cache runs `clean_all_cache_files` in the real mode and logs one summary line (no progress dialog; the sizes refresh when the page is reopened); the mock only logs a made-up line.
- Reference folders: Duplicates, Similar Images and Similar Videos show the original as the header row of its group; Music Duplicates has no reference support in `czkawka_core`, the flat tools just skip the reference folders.
- Translations: texts are translated by their English wording from Krokiet's `krokiet.ftl` (`widgets/src/i18n.rs`); the scan summaries and the delete, link, rename, move, optimize and EXIF summaries use Krokiet's messages with their values (`i18n::fl`), the confirmation counts and the all-in-group warning too, but the preset Save/Load/Reset messages use Krokiet's too, but the other settings messages and multi line entries stay English, and only the Latin script languages are offered (bundled fonts). Audio player is not ported. Column widths are saved in the preset with the settings. Settings Save and Load write `krokiet_zelazo_preset_N.json` in the config folder in the real mode (the first preset loads at start); the file is this port's own, but the search, cache, preview and similarity settings are also written to Krokiet's `config_preset_N.json` (other keys of that file are kept) and read from it when the port's file does not exist yet.

## Scan progress

- No progress panel for processing actions (delete, move, hardlink, optimize, clean EXIF): the file functions in `backend/files.rs` run as one `Task::run` without per-file reports; Krokiet shows the core progress for them.
- The sliding bar of an indeterminate stage is stepped every 33 ms by a message instead of every frame.

## Verify

- The window size and the manual scale were checked in the harness and in the preset file round trip, not in a real window (the first size message applies the saved scale; the size is read for the first preset only, saved into the chosen one on close).
- The folder chooser falls back to the desktop portal (`file-portal`) where zenity and kdialog are missing; zelazo wrote it without a portal to test against.

- `src/backend/` was only run on small directories made by tests; similar videos, music and EXIF are covered only by an empty-directory smoke test.


- Crop with Re-encode is tested with the default codec only (no other codec or quality combination).
- Light theme: row, zebra and header colors follow Krokiet now; the other light colors (dialogs, buttons) were not compared yet.
- Disk Usage: the rings depth, treemap headers and borders and the Detail sliders are saved in the `disk_usage` object of Krokiet's preset file (same keys as Krokiet: `depth`, `folder_headers`, `nested_borders`, `group_exponent`, `min_item_px`, `folder_block_px`), not checked against a file written by Krokiet; the Detail sliders are applied to the port's own treemap layout; the zoom (click a folder, zoom out, back to the whole scan) works on the mock sample (`--state disk_zoomed` shows it), not checked against Krokiet's look.
- Custom Select "Save and restore filter data" is stored in Krokiet's `config_custom_select_state.json` and the flag in `config_preset_0.json` (real mode only); the column order of the saved filters is the port's, so a file written by Krokiet for another column set is ignored. Not checked against a file written by Krokiet.

## Gallery

- The scroller on the "Text and scroll" page shows no visible scroll bar (same difference as in the Other apps popup).
