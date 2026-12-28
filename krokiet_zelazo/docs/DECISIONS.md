# Decisions

## General

- Separate cargo workspace, not a member of the czkawka one: an experimental frontend must not slow down or break the builds, lockfile and CI of the other frontends. Cost: its own `Cargo.lock` and `target/`.
- Shares `czkawka_core` by path: one scanning engine, so a fix there reaches every frontend.
- Look 1:1 with Krokiet (sizes, texts, key bindings, screens): the port is judged by what the user sees, and it is the way to find what zelazo lacks.
- zelazo as a git dependency on qarmin/zelazo, never a copy of its sources: framework changes are made in the zelazo repository and recorded in `EXTERNAL_DEPS.md`.
- Newest Symphonia (PR 635) through a patch: tests the fork on a real application; removed when the PR is merged or released.

## Data sources

- Real and mock are chosen at runtime (`--mock`), not by a cargo feature as `BEST_PRACTICES.md` of zelazo suggests: the same binary makes the screenshots and lets anyone try the interface without risk, and the mock data costs only a few kilobytes. The mock never touches the disk.
- TODO decision: a cargo feature that removes the mock from release builds, if it turns out to matter.

## Settings files

- The port reads and writes Krokiet's own files in the same layout, so both programs share the settings: the general file `config_general.json` (theme, language, scale, tool visibility, select popup choices, load flags, window size, default preset) and `config_preset_N.json` (the tool settings and paths). Why: a user can switch between the programs and keep what they set. Keys the port does not model are left alone when it writes, and every value is written with the type Krokiet reads.
- What Krokiet has no place for goes to the port's own `krokiet_zelazo_preset_N.json` (every switch, column widths and locks, the preset name): the shared files must stay readable by Krokiet.
- The general settings belong to no preset: loading or resetting a preset leaves them, as in Krokiet.
- Closing the window saves the chosen preset and the general file; a start from the command line without `-p` uses the reserved preset (`CLI Folders`, always the last entry of the list) and keeps `default_preset`, so a one-off folder never overwrites the user's preset.
- The number of presets is variable as in Krokiet (3 regular ones by default, at most 50, then the reserved one); New, Duplicate and Delete shift the files `krokiet_zelazo_preset_N.json` and `config_preset_N.json`. A preset with unsaved changes (orange dots, as Krokiet's `ChangeDot`) cannot be switched away from until it is saved or loaded.
- The scan scope (folders, excluded items, extensions, sizes) lives in named sets shared by all presets (`folder_sets`, `default_folder_set` of `config_general.json`), and a tool may have its own set or own values (`tool_scopes` of the preset file); the shown tool's folders and the text fields are its working copy and are flushed into the store on a tool change, on opening a popup, on save and on close (`scope_sync.rs`). Why: the same JSON as Krokiet, so both programs share the sets.

- Bulk rename, Fix extension and Move never overwrite an existing file (Krokiet renames over it where the system allows): a rename that silently destroys another file is data loss, so it fails with "already exists" instead. Rename of a bad name rejects `\\` too.
- Dates are shown as `%Y-%m-%d %H:%M:%S` and sorted as that text, which is the order of the timestamps (only the repeated hour of a clock change can differ).

## Non-goals

- No Android in this port until the base is solid (see `TODO.md`). No sound after a scan: a notification is enough (removed from Krokiet too). Texts are translated by their English wording from Krokiet's `krokiet.ftl` (`widgets/src/i18n.rs`).
- No rendering spinner in Disk Usage: Krokiet shows it while a raster picture is drawn in a worker, the port draws the chart as vector elements on every frame, so there is no wait to show.

## Millions of items

- The treemap is one picture plus an element per folder name, not an element per box: a disk has tens of thousands of boxes and the hover card rebuilds the view at every pointer step (measured: 330 ms per step with elements, 9 ms with the picture, debug build, 59 000 boxes). The rings drop sectors shorter than a pixel for the same reason.
- Big values are freed by the `reaper` thread and big messages carry their payload in a `Handoff`, because the runtime clones every message for its log and drops the state on the window's thread (a File Search table of 7 million names took seconds each way). Closing a real window ends the process right after saving.
- The log is Krokiet's (`czkawka_core::common::logger::setup_logger`): terminal at info, rotating file `krokiet_zelazo.log` in the cache folder at debug, only the modules `krokiet*`, `czkawka*` and `zelazo*` pass (`src/logging.rs`). It starts for the real window only, before the window exists, so zelazo's startup report (system, cpu, graphics, drawing; target `zelazo`) lands in the same log instead of raw stderr lines; the mock window and the tests have no logger (zelazo then prints its report to stderr). Logged: version and features, the folders chosen, ffmpeg hardware, every scan (start, end with time and counts, stop, problems), every file action (counts and failures), saving on close. Nothing prints with `eprintln!`, stdout is for the command line only.
