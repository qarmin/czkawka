# External dependencies: problems, workarounds, pitfalls

Only what is current is listed; an entry that is fixed upstream or no longer applies is deleted. Nothing is reported upstream without asking the owner.

zelazo is a git dependency on qarmin/zelazo (branch `master`). Fixes the port needs are made in a local checkout and pushed after asking. `just update-zelazo` moves the locked revision, `just check-deps` verifies the build.

## To report / reported

Status of every entry below: to report (nothing is reported yet). The zelazo revision in each entry is the one it was seen on; recheck on the locked one before reporting.

### A `Layer::Popup` list inside a `Layer::Modal` dialog is drawn under later rows of the dialog
The open list of a combo box (`src/widgets/combo.rs`) was hidden by the combo boxes and rows after it in the tool settings popup, and the harness refused a press on its items (`Covered`). Layers compare first, so a Popup list is below everything in a Modal. Workaround: the list is on `Layer::Keyboard`, which sits above dialogs and is not an outside press for them. A proper "popup above its dialog" layer would be cleaner.

### The bundled fonts have no emoji
A text with an emoji (Krokiet's Bad Names hint "(😀, 🎉, etc.)") draws empty boxes and the checker reports `W-RENDER-004`. Workaround: `i18n::tr` drops a parenthesis with an emoji in it and lone emoji (`src/widgets/i18n.rs`). A color emoji font in the framework (or a fallback to a system one) would show them as Krokiet does.

### A tooltip counts as overflow of a scrolling list that does not clip sideways
`with_tooltip` of a button at the right edge of a list that scrolls vertically only makes `W-LAYOUT-003` ("the box neither clips nor scrolls"), because the hint reaches out of the box. Workaround: `overflow_x: Clip` on the list (`src/bottom.rs`). The checker could skip a `Layer::Tooltip` descendant, as it does for a popup child.

### The command line explorer cannot take the theme of the application
`krokiet --mock --explore SEED` (zelazo `cli_explore::run` builds `Explore::new(seed)` without `.themes(..)`) checks the application against zelazo's own default themes, so every Krokiet token reports `E-THEME-004` ("token color.tab is not defined by the theme dark") and the real findings drown. Workaround: `tests/explore.rs` passes `.themes(vec![theme()])`; run more seeds by changing its range. Fix would be an `ExploreRequest::themes` or the harness theme being used.

### A damage repaint differs from a full render by two pixels
zelazo rev d0e8133 (`Explore::new(72).steps(500)` on `still(Tool::DuplicateFiles)` at 1100x760, mock, dark theme) reports at step 497 `E-RENDER-003` "repainting 1 regions gave 2 different pixels than a full render, within 1x2 at 999,273". The port has no custom painting there, so the region cache of the renderer looks at fault. The same error shows with seed 4 started from Similar Images (step 310, 10 pixels at 1001,236). Workaround: none, the explorer test runs other seeds.

### Over a scroll bar nothing is hovered, so a bar that depends on hover vanishes under the pointer
zelazo rev d0e8133: `HarnessCore::hovered_at` and `hover` return no node over a scroll bar ("so nothing behind it lights up"), and the scene draws a bar with the idle color and the rest thickness when its node is not in the hover chain. With `color.scroll_bar_idle` fainter than the thumb and `space.scroll_bar_hover` wider than `space.scroll_bar`, a bar is clear while the pointer is over the list but thin and nearly invisible as soon as the pointer reaches the bar itself, the opposite of the wanted behaviour (the real window is reported to behave the same). Workaround: the Krokiet themes (`src/widgets/krokiet.toml`) give the bar the same color and thickness at rest and on hover (6 px, 38% alpha), so nothing changes under the pointer; the widening of the old version is lost (`tests/scrollbar.rs`).

### A view cannot read the scale factor of its window
zelazo rev d0e8133: `ViewCx` has no device pixel ratio (only the harness has `scale_factor`), so the Disk Usage treemap, a picture painted by the port for the size of its box, is made for 1x pixels and is soft on a hidpi window (`TODO.md`, Millions of items). Workaround: none. A `ViewCx::scale_factor()` would let the port paint the picture at the real resolution.

### A combo box changes only its border when pressed
zelazo rev decabda (`zelazo-scene` `builder/states.rs`): for `Role::ComboBox` and `Role::TextInput` the `-hover` and `-pressed` variants apply to the border only, so the combo boxes of `krokiet.toml` never show `combo_fill-pressed` (Krokiet fills a pressed combo box with a darker grey). Workaround: none, the pressed fill stays as at rest (`widget_gallery_1`).

## Pitfalls

### A long text in a fixed height row wraps and overflows
`text()` wraps by default, so a long path made the row grow 2 px past its box (`W-LAYOUT-003`). The fix is an explicit ellipsis (`controls::text_line`).

### An application can measure a text only through the caret offsets
`ViewCx::caret_offsets` gives the width of a one-line text (the last offset), which is what the port uses to size the left panel to the widest translated tool name (`left_panel::panel_width`) and to elide table cells. There is no direct `measure(text, typography)` and no way to measure a wrapped text's height before building the view; a layout that sizes a column to its widest child (max-content width) would remove the need.

### `on_scroll` is told only by a node that can scroll
zelazo rev d0e8133: a `Role::Canvas` with `on_scroll` hears nothing from the wheel unless it has content to scroll (`scroll_at` returns `None`), and no check warns about it. The Disk Usage wheel zoom did nothing for that reason. Workaround: `wheel_zooms()` with `on_pinch` (the plain wheel then zooms, Ctrl + wheel scrolls), as an image viewer does (`src/disk_usage.rs`, `src/disk_rings.rs`). A `W-APP-` check for a handler a node can never get would have found it.

### `pointer_over` has no position on the first hover
zelazo rev d0e8133: the first `hover` over a node that has just started reading `pointer_over` makes `is_hovered` true but `pointer_over` returns `None` until the next move, so a harness test of a hover card has to move the pointer twice (`the_card_is_shown_over_every_part_of_the_treemap`). In a real window moves follow at once.

### `open::that_detached` forks the whole process
open 5.4.5 on Linux: `that_detached` and `that_detached_with_timeout` add `pre_exec(setsid)`, and a `pre_exec` makes `std::process::Command` use `fork` instead of `posix_spawn`. With a process of 4 GB resident memory a spawn took 141 ms against 1.4 ms without `pre_exec` (measured), on the window's thread, so opening a file after a big scan froze the window. Workaround: `backend::files::launch` takes `open::commands(path)` and spawns them itself without `pre_exec`, a thread reaps the child. A detached child needs no `setsid` when its parent outlives it.
