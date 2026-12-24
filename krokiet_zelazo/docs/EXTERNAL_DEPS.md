# External dependencies: problems, workarounds, pitfalls

Status: to report / reported / fixed upstream / pitfall (not a bug). Nothing is reported upstream without asking the owner.

## 1. zelazo (git dependency on qarmin/zelazo)

zelazo is used as `git = "https://github.com/qarmin/zelazo"` (default branch) in the root and in `widgets/`. Fixes the port needs are made in a local checkout, pushed after asking, and recorded below with their status. `just update-zelazo` moves the locked revision, `just check-deps` verifies the build. Pin `branch` or `rev` while a needed change is not yet on the default branch.

### 1.1 The `zelazo` facade did not re-export everything an application needs
Fixed: `behavior`, `gpu`, `text`, `text_core`, `video` are re-exported. Status: fixed in zelazo (verify it is on the default branch).

## 2. Symphonia (PR 635, branch `all_decoders` of qarmin/Symphonia, 0.6.1)

### 2.1 Every crate of the workspace must be listed in `[patch.crates-io]`
Patching only `symphonia` keeps the codecs (`symphonia-codec-opus` and others) from the registry, so they are missing or duplicated; patching only the new crates leaves `symphonia` itself on crates.io and cargo warns "patch ... was not used in the crate graph" for each of them. Workaround: the full list in `Cargo.toml`. Status: pitfall.

### 2.2 `czkawka_core` does not know the new formats
`czkawka_core/src/common/consts.rs` lists the audio extensions by hand (comment: "features = all"), so files that only the fork can decode (opus, wavpack, ape, tta, ac3, ...) are not even collected by Similar Music and Broken Files. Workaround: none yet, see `docs/TODO.md` (needs a change in `czkawka_core`, shared with the other frontends). Status: to do here.

### 2.3 `rodio` 0.23 depends on Symphonia 0.5
The audio player of Krokiet would use the registry 0.5 line next to the patched 0.6 one (two copies of every codec). This port has no audio playback yet. Status: pitfall.

## 3. cargo

### 3.1 A `[patch]` of a path dependency's crates-io dependencies has to be in the root manifest
`czkawka_core` is a path dependency, so the Symphonia patch cannot live in `czkawka_core/Cargo.toml` (patches there are ignored); it is in `krokiet_zelazo/Cargo.toml`. Status: pitfall.

## 4. czkawka_core (shared, path dependency)

### 4.1 `set_config_cache_path_test` existed only under `cfg(test)`
Now public (`czkawka_core/src/common/config_cache_path.rs`), so an integration test of another crate can point the cache and the config at a temporary directory. The port still uses `CZKAWKA_CACHE_PATH` and `CZKAWKA_CONFIG_PATH` in `backend::init_paths`. Status: fixed in this repository.

### 4.2 A tool used without `set_config_cache_path` panicked inside the scan
`get_config_cache_path` returns `None` when nothing was set instead of panicking, so a scan without the paths runs without a cache. `backend::scan` still initialises the paths first and sets the stop flag after a caught panic (other panics of a tool can leave the progress thread sending). Status: fixed in this repository.

## 5. zelazo (more, all fixed in the local checkout)

### 5.1 `zelazo::app::Sender` was not exported
`pub use inbox::{Inbox, Sender}` now. Status: fixed in zelazo (verify it is on the default branch). The port has no helper that takes a `Sender` yet (`real_scan.rs` passes its closure).

### 5.2 A long text in a fixed height row wraps and overflows
`text()` wraps by default, so a long path made the row grow 2 px past its box (`W-LAYOUT-003`). The fix is an explicit ellipsis (`controls::text_line`). Status: pitfall; the diagnostic found it, which is what it is for.

### 5.3 A pointer event did not say which button
`PointerPress::button` and `Element::on_middle_press` now exist; the table header locks a column on a middle click as Krokiet does (`widgets/src/table.rs`). Status: fixed in zelazo (verify it is on the default branch).

### 5.4 No folder chooser without zenity or kdialog
`FileDialog` falls back to the XDG desktop portal with zelazo's `file-portal` feature (enabled in `Cargo.toml`). Written without a portal to test against: untested on a real desktop, see `docs/TODO.md`. Status: fixed in local zelazo (to verify).

### 5.5 The application was not told when the window is resized or closed
`App::window_resized` (a message, the first one comes with the first frame), `ViewCx::window_size` and `App::on_close`. The port keeps the size and writes `window_width` and `window_height` into Krokiet's preset file on close, and starts with them when "Load windows size at startup" is checked (`src/host.rs`, `krokiet_config.rs`). Status: fixed in zelazo (verify it is on the default branch).

### 5.6 No way to scale the whole application at run time
`Task::set_zoom` (0.5 to 3.0). "Use manual application scale" and the slider apply it at once, also at start (`src/host.rs`); Krokiet needs a restart. Status: fixed in zelazo (verify it is on the default branch).

### 5.7 No sound or notification API
`Task::notify` and `Task::play_sound(Sound::Complete)`; the shell runs `notify-send`, `canberra-gtk-play`, `paplay` or `pw-play` (Linux only). The port's own helpers are gone. Status: fixed in zelazo (verify it is on the default branch).

### 5.8 Hover went through a scroll bar to the items behind it
The harness and the window resolve the hover with `Harness::hovered_at`, which stops at a scroll bar like a press does. Status: fixed in zelazo (verify it is on the default branch).

### 5.9 A `Layer::Popup` list inside a `Layer::Modal` dialog is drawn under later rows of the dialog
The open list of a combo box (`widgets/src/combo.rs`) was hidden by the combo boxes and rows after it in the tool settings popup, and the harness refused a press on its items (`Covered`). Layers compare first, so a Popup list is below everything in a Modal. Workaround: the list is on `Layer::Keyboard`, which sits above dialogs and is not an outside press for them. A proper "popup above its dialog" layer would be cleaner. Status: to report (pitfall).

### 5.10 No start hook and no quit in the pinned zelazo
The pinned zelazo revision of `Cargo.lock` has no `App::init` (newer checkouts do) and no `Task::quit`. The port starts the `--scan` scan from the first `WindowResized` message and ends `--exit` with `std::process::exit(0)` after `on_close` (`src/startup.rs`, `src/lib.rs`). Status: pitfall; use `init` and a quit task after updating the dependency. Also no minimum window size in `WindowOptions` (Krokiet 300x300).

### 5.11 An application can measure a text only through the caret offsets
`ViewCx::caret_offsets` gives the width of a one-line text (the last offset), which is what the port uses to size the left panel to the widest translated tool name (`left_panel::panel_width`) and to elide table cells. There is no direct `measure(text, typography)` and no way to measure a wrapped text's height before building the view; a layout that sizes a column to its widest child (max-content width) would remove the need. Status: pitfall, not a bug.

### 5.12 The bundled fonts have no emoji
A text with an emoji (Krokiet's Bad Names hint "(😀, 🎉, etc.)") draws empty boxes and the checker reports `W-RENDER-004`. Workaround: `i18n::tr` drops a parenthesis with an emoji in it and lone emoji (`widgets/src/i18n.rs`). A color emoji font in the framework (or a fallback to a system one) would show them as Krokiet does. Status: to report (missing font).

### 5.13 A tooltip counts as overflow of a scrolling list that does not clip sideways
`with_tooltip` of a button at the right edge of a list that scrolls vertically only makes `W-LAYOUT-003` ("the box neither clips nor scrolls"), because the hint reaches out of the box. Workaround: `overflow_x: Clip` on the list (`src/bottom.rs`). The checker could skip a `Layer::Tooltip` descendant, as it does for a popup child. Status: to report (checker).

### 5.14 The command line explorer cannot take the theme of the application
`krokiet_zelazo --mock --explore SEED` (zelazo `cli_explore::run` builds `Explore::new(seed)` without `.themes(..)`) checks the application against zelazo's own default themes, so every Krokiet token reports `E-THEME-004` ("token color.tab is not defined by the theme dark") and the real findings drown. Workaround: `tests/explore.rs` passes `.themes(vec![theme()])`; run more seeds by changing its range. Fix would be an `ExploreRequest::themes` or the harness theme being used. Status: to report.

### 5.15 A damage repaint differs from a full render by two pixels
zelazo rev d0e8133 (`Explore::new(72).steps(500)` on `still(Tool::DuplicateFiles)` at 1100x760, mock, dark theme) reports at step 497 `E-RENDER-003` "repainting 1 regions gave 2 different pixels than a full render, within 1x2 at 999,273". The port has no custom painting there, so the region cache of the renderer looks at fault. The same error shows with seed 4 started from Similar Images (step 310, 10 pixels at 1001,236). Workaround: none, the explorer test runs other seeds. Status: to report (not reported).

### 5.16 `on_scroll` is told only by a node that can scroll
zelazo rev d0e8133: a `Role::Canvas` with `on_scroll` hears nothing from the wheel unless it has content to scroll (`scroll_at` returns `None`), and no check warns about it. The Disk Usage wheel zoom did nothing for that reason. Workaround: `wheel_zooms()` with `on_pinch` (the plain wheel then zooms, Ctrl + wheel scrolls), as an image viewer does (`src/disk_usage.rs`, `src/disk_rings.rs`). Status: pitfall, a `W-APP-` check for a handler a node can never get would have found it.

### 5.17 `pointer_over` has no position on the first hover
zelazo rev d0e8133: the first `hover` over a node that has just started reading `pointer_over` makes `is_hovered` true but `pointer_over` returns `None` until the next move, so a harness test of a hover card has to move the pointer twice (`the_card_is_shown_over_every_part_of_the_treemap`). In a real window moves follow at once. Status: pitfall.

### 5.18 `open::that_detached` forks the whole process
open 5.4.5 on Linux: `that_detached` and `that_detached_with_timeout` add `pre_exec(setsid)`, and a `pre_exec` makes `std::process::Command` use `fork` instead of `posix_spawn`. With a process of 4 GB resident memory a spawn took 141 ms against 1.4 ms without `pre_exec` (measured), on the window's thread, so opening a file after a big scan froze the window. Workaround: `backend::files::launch` takes `open::commands(path)` and spawns them itself without `pre_exec`, a thread reaps the child. Status: pitfall (a detached child needs no `setsid` when its parent outlives it).

### 5.19 Over a scroll bar nothing is hovered, so a bar that depends on hover vanishes under the pointer
zelazo rev d0e8133: `HarnessCore::hovered_at` and `hover` return no node over a scroll bar ("so nothing behind it lights up"), and the scene draws a bar with the idle color and the rest thickness when its node is not in the hover chain. With `color.scroll_bar_idle` fainter than the thumb and `space.scroll_bar_hover` wider than `space.scroll_bar`, a bar is clear while the pointer is over the list but thin and nearly invisible as soon as the pointer reaches the bar itself, the opposite of the wanted behaviour (the real window is reported to behave the same). Workaround: the Krokiet themes (`widgets/src/krokiet.toml`) give the bar the same color and thickness at rest and on hover (6 px, 38% alpha), so nothing changes under the pointer; the widening Slint does is lost (`tests/scrollbar.rs`). Status: to report (a bar the pointer is over should count as hover of its node).

### 5.20 A view cannot read the scale factor of its window
zelazo rev d0e8133: `ViewCx` has no device pixel ratio (only the harness has `scale_factor`), so the Disk Usage treemap, a picture painted by the port for the size of its box, is made for 1x pixels and is soft on a hidpi window (`TODO.md`, Millions of items). Workaround: none. A `ViewCx::scale_factor()` would let the port paint the picture at the real resolution. Status: to report (missing API).

### 5.21 A combo box changes only its border when pressed
zelazo rev decabda (`zelazo-scene` `builder/states.rs`): for `Role::ComboBox` and `Role::TextInput` the `-hover` and `-pressed` variants apply to the border only, so the combo boxes of `krokiet.toml` never show `combo_fill-pressed` (Krokiet fills a pressed combo box with a darker grey). Workaround: none, the pressed fill stays as at rest (`widget_gallery_1`). Status: to report (a way for a widget to ask for the fill variant too).
