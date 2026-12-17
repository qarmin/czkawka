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
