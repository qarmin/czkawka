# Comparison with Krokiet (Slint)

How the port is compared with Krokiet and what still differs. The screens are the same on both sides: Krokiet draws them itself in screenshot mode (`KROKIET_SCREENSHOTS=<dir>`, `krokiet/src/screenshots.rs`), the port with `examples/compare_screens.rs`, both on the same fixture and with the same font (Noto Sans) and a 1100x900 window.

## Workflow

- `scripts/compare/fixture.sh <dir>` makes the files both sides scan.
- `scripts/compare/krokiet_shots.sh <out>` builds and runs Krokiet in screenshot mode on clean settings (Xvfb).
- `cargo run --example compare_screens -- <out> <fixture> [dark|light]` makes the port's pictures with the same names (`tool__<key>`, `tool_settings__<key>`, `popup__<name>`, `screen__<name>`).
- `scripts/compare/upload.py --variant dark <krokiet dir> <zelazo dir> --variant dark <gallery dirs> --variant light ...` sends everything (screens and gallery, every theme) in one request to data_storer (project `czkawka-krokiet-screens`) as two snapshots and one comparison page. The theme is a `filters` entry of each screen (`home/main--dark`), so the page has a `theme` select (any other key, e.g. `--variant scale=2`, gets its own select without a server change); the gallery is its own group.
- The SemiBold file of Noto Sans names itself a family of its own ("Noto Sans SemiBold"), so Slint never found weight 600 and drew its bold text regular; `krokiet_shots.sh` adds a fontconfig scan rule that files it under "Noto Sans". On a system where the bold face is a real member of the family Krokiet is bold anyway.
- Both sides print a fixed scan duration (`20ms`, `FIXED_SCAN_TIME` in `krokiet/src/screenshots.rs` and `compare_screens.rs`), so the status lines ("Found X files in Y") are identical between runs of one backend; the scans themselves still run on the fixture.
- `examples/font_probe.rs` and `COMPARE_RASTER=<hinting>:<coverage>` compare text rasters; `COMPARE_ONLY=<name>` makes one picture.

## Differences

### Whole application

- Scroll bars: 6 px thick and visible at all times (Slint's is a 2 px line that widens to 6 px near the pointer), because zelazo hides the hover from a node while the pointer is over its bar (`docs/EXTERNAL_DEPS.md` 5.19); the gallery pages hide the bar of the page scroller like Slint's pages.
- Popup borders are painted over the content as in Slint (`confirm::border_overlay`).

- Titles of all popups are bold with a close cross as in Slint's `PopupBase`; the Settings title shows the orange unsaved marker while the preset has changes; Delete, Trash and delete-preset have a red OK. The scan scope button, the Scan scope window and the Search settings (sets, values, tools with their own scope) are ported from Krokiet's "Folder presets" change; the remaining differences are the scroll bars (zelazo's bar is 6 px at rest and a test keeps it easy to grab, Slint's is 2 px until the pointer comes) and 1 px in a few row heights.

### Result list

- Column widths and positions match, apart from raster noise.

### Tools

- Tool settings popups: Big Files matches to the pixel in rows and borders, the others within a few pixels (Disk Usage rows 2 px lower in the port); in the Disk Usage screen the chart of Krokiet is an image rendered for an area 25 px shorter than the one it sits in (it stays that size however long the screenshot waits), so its treemap stops above the action row and is laid out differently; the port lays the treemap out for the whole area, which is what the real application should do.
- A tool without settings opens an empty popup titled "Subsettings -" in Krokiet; the port copies it. Clean Outdated Cache has no footer band in Krokiet (`confirm::frame_plain`); the Move popup shows no count line while nothing is selected.
- Disabled buttons use the disabled text colour and, in the light theme, a dark border as in Slint.
- Every real scan honours the minimum file size of the settings (16 KiB by default) as Krokiet does, so the one-byte `Report .PDF` and `picture.txt` of the fixture are not listed by Bad Names and Bad Extensions on either side.
- The Krokiet screenshot mode sets the trash popup text as the real confirmation does (with the note about volumes), because it opens the popup directly.
- The treemap is cut like `czkawka_core`'s layout (halves of the list across the longer side), so the tiles are the same as Krokiet's in the same area; only the area differs (the stale chart above) and the finest tiles, which Krokiet draws a little more of.
- Custom select: matches (the column filter table, Full Path first, Save and restore option; the saved filters are kept only while the program runs).

### Text

- Fixed: the port was about 25% heavier than Slint (Smooth hinting and Fuller coverage); `text_coverage = "linear"` in `widgets/src/krokiet.toml` matches Krokiet's ink within 1%.

## Widget gallery

`--gallery PAGE` (`just gallery PAGE`, pages 0 to 5: buttons, inputs, tabs and menus, icons, text and scroll, tables) shows every base widget in every state: rest, hovered, pressed, focused (painted statically with `shown_as`) and disabled, checked and unchecked, long text, with icon. `compare_screens` writes the pages as `screen__widget_gallery_<page>` in both themes. `tests/gallery.rs` sweeps every page in dark and light for diagnostics and faults in every pose. Use it to verify a state colour (disabled border, disabled label, combo box fill) before looking at a whole screen.

Krokiet draws the same gallery in screenshot mode (`krokiet/ui/gallery.slint`, `krokiet/src/screenshots_gallery.rs`, same names `screen__widget_gallery_<page>`, same 1100x900 window, 170/150 px columns, 8 px gaps) with its real components: std-widgets `Button`, `CheckBox`, `ComboBox`, `Slider`, `LineEdit`, `TextEdit`, `ListView`, plus `TabItem`, `HelpIcon`, `IconButton`, `SelectableTableView` (header, rows, group header, checked, selected and hovered rows) and a copy of the `PopupBase` frame (the popup itself cannot be shown inline), the context menu frame. It is part of the normal screenshot run; `KROKIET_SCREENSHOTS_ONLY=screen__widget` makes only the gallery, `COMPARE_ONLY=screen__widget_gallery` the same for the port.

The compare view of two pictures is captured as `compare__<name>` in eight configurations (plain, info bar, difference, split, overlay, difference and info of a group with other resolutions, split of the third group) over the similar pictures of the fixture (`photos/similar`, made by `scripts/compare/fixture.sh`). Krokiet opens each through `KROKIET_SCREENSHOTS` (`ImageCompareOverlay.shot_mode`, `COMPARES` in `krokiet/src/screenshots.rs`), the port in `compare_screens` (`COMPARES`); `KROKIET_SCREENSHOTS_ONLY=compare__` and `COMPARE_ONLY=compare__` limit a run. The fixture is made once: delete `tmp/compare/fixture` to rebuild it.

Slint has one pointer and one focus owner per window, so the hovered, pressed and focused cells cannot be shown at once: the screenshot code moves the pointer onto each cell (pressed: press, then release away from the cell so nothing is clicked), photographs the window and copies that cell into the page picture. Focus is a press followed by Backtab and Tab (keyboard focus). The overlay is only built while `GalleryState.page >= 0`, so the application is unchanged.

Hovered and pressed are posed by moving the pointer near the left edge of the cell (Slint widgets sit at the left of their 150 px cell, many are narrower than half of it); the fluent `Button` is nearly the same hovered as at rest, pressed dims its label. The buttons of both galleries are 30 px tall (as in the application, where the row stretches them), icon-only buttons 44x32 with the large icon as in the path bars, dialog and menu rows sit on the dialog colour because Slint's fill is translucent.

Both sides are made deterministic: no caret (the Slint photo is held 750 ms so the blink is in its dark half), no selection (a Right key collapses what Tab selects), no focus ring in the port (`focus_ring_width = 0` in `krokiet.toml`; zelazo draws no ring for width 0, other themes keep it). A few rows sit on the dialog colour on both sides because Slint's fills are translucent (combo box, slider, menu items). The focused slider is drawn pressed (small dot) because Slint does so. Helper scripts for the pixel comparison are in `tmp/` only.

Known differences:

- The tab, menu item, help icon and framed icon cells have no focused column in Slint (not focusable).
- The Slint icon page uses the icons that exist in `krokiet/icons`.
- The open combo box list has no Slint counterpart (a popup is not poseable) and is not in the port's gallery either.
- The remaining pixel differences are text raster (sub-pixel position of glyphs, about half a pixel), the scroll bars (the text and icon pages) and the shading of the two add icons (`file_add`, `folder_add`: Slint stretches them over a square in the gallery with a darker left band, the port stretches them the same way but draws the band thinner).
- The focused slider sits one step on (Slint's gallery focuses it with the right arrow), which the port copies as a value.

- Disk Usage treemap: painted like Krokiet's image (1 px line along the right and bottom of every box, folder bands with a hatch, grey header bars, labels elided with an ellipsis); the hover card is one long line per element (title, size, share, kind pill, path), sized to its content and capped like Slint's; the toolbar, the zoom buttons and the folder shown share one wrapping row.
