# Architecture

One zelazo application (`Cedinia: App`) in one crate that is both a `cdylib` (the APK loads it and calls `android_main`) and an `rlib` plus a binary for the desktop.

- Elm loop: `Cedinia` state, `Msg`, `update`, `view` (`src/lib.rs`). `Screen` is Home, Tool(tool), Directories or Settings; a bottom bar switches the last three places, a tool is opened from a card of Home.
- `ToolState` (`src/state.rs`) keeps one tool's phase, rows, checked paths, summary and stage; every tool has its own, so a finished scan stays when another tool is opened.
- A scan is a zelazo `Task::stream`: a worker thread runs the `czkawka_core` tool (`backend::scan`), sends `Progress` messages at most every 100 ms and ends with `Finished`. A scan has a number, and a message of an older one is ignored. Stop sets the tool's stop flag.
- Removal is `Task::run(backend::remove)`; rows of the removed paths (and groups left with one file) leave the list.
- `store.rs`: JSON file `cedinia.json` in the config folder of `czkawka_core`, loaded by `Cedinia::persistent()` and saved after every change of a directory or a setting. `dirs.rs`, `volumes.rs`: directory lists, volumes from `/proc/mounts`, folder picker.
- `views/`: `home`, `tool` (actions, progress, `virtual_list` of rows, delete dialog), `directories`, `settings`, `nav`; `views/mod.rs` has the shared pieces (page with the safe area of the system bars, a pressable row, two-line text). Keys live in `keys.rs`.
- Android: `android.rs` points `czkawka_core` at the private directory of the app, picks the CPU renderer on an emulator and runs `run_app_in`. The padding for the status and navigation bars comes from `ViewCx::safe_area`.
- Tests (`tests/`) use the zelazo harness over the mock; pictures go through `--png`.
- `look/`: Cedinia's own look on zelazo primitives: `cedinia.toml` (dark gold and light paper themes with the tool colors), `tokens.rs`, SVG icons (`assets/icons`), and the widgets every screen uses (top bar with logo and status, bottom bar with an icon per place, tool card with a round colored icon, section header, round start button). The screens are: Start, the last opened tool, Directories, Settings.
