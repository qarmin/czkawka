# External dependencies

Bugs, gaps and pitfalls in external dependencies, each with the place of its workaround in Krokiet. Only what is current is listed: an entry that is fixed upstream or no longer applies is deleted. Nothing is reported upstream without asking the owner.

The status is empty while the entry is still to report, and `reported - <link>` (or a short note) once there is more to say.

zelazo is a git dependency on qarmin/zelazo (branch `master`). Fixes Krokiet needs are made in a local checkout and pushed after asking. `just update-zelazo` moves the locked revision, `just check-deps` verifies the build.

## To report

### zelazo (checked against the locked 58cdd83; the popup in a modal, emoji, tooltip overflow and the damage repaint entries were not run again)

Report at: https://github.com/qarmin/zelazo/issues

| What | Where in Krokiet (workaround) | Status |
|---|---|---|
| A `Layer::Popup` list inside a `Layer::Modal` dialog is drawn under later rows of the dialog and the harness refuses a press on its items (`Covered`), because layers compare first. Example: the open combo box in the tool settings popup. | the list is on `Layer::Keyboard`, above dialogs and not an outside press for them (`src/widgets/combo.rs`); a "popup above its dialog" layer would be cleaner | |
| The bundled fonts have no emoji: a text with one (Bad Names hint "(😀, 🎉, etc.)") draws empty boxes and the checker reports `W-RENDER-004`. A color emoji font or a fallback to a system one is missing. | `i18n::tr` drops a parenthesis with an emoji in it and lone emoji (`src/widgets/i18n.rs`) | |
| A tooltip of a button at the right edge of a list that scrolls vertically makes `W-LAYOUT-003` ("the box neither clips nor scrolls"), because the hint reaches out of the box. The checker could skip a `Layer::Tooltip` descendant, as it does for a popup child. | `overflow_x: Clip` on the list (`src/bottom.rs`) | |
| `krokiet --mock --explore SEED` (`cli_explore::run` builds `Explore::new(seed)` without `.themes(..)`) checks the application against zelazo's default themes, so every Krokiet token reports `E-THEME-004` ("token color.tab is not defined by the theme dark") and the real findings drown. Needs an `ExploreRequest::themes` or the harness theme being used. | `tests/explore.rs` passes `.themes(vec![theme()])` | |
| A damage repaint differs from a full render by two pixels: `Explore::new(72).steps(500)` on `still(Tool::DuplicateFiles)` at 1100x760, mock, dark theme, step 497 `E-RENDER-003` "repainting 1 regions gave 2 different pixels than a full render, within 1x2 at 999,273"; seed 4 from Similar Images gives 10 pixels at 1001,236. There is no custom painting there, so the region cache looks at fault. | none, the explorer test runs other seeds | |

## Pitfalls (not bugs)

### zelazo

| What | Where in Krokiet (workaround) | Status |
|---|---|---|
| `text()` wraps by default, so a long path makes a fixed height row grow past its box (`W-LAYOUT-003`, its hint names `Element::ellipsis()`). | an explicit ellipsis, `controls::text_line` | |
| A `Role::Canvas` with `on_scroll` hears nothing from the wheel unless it has content to scroll (`scroll_at` returns `None`); the checker now says so with `W-APP-002`. | `wheel_zooms()` with `on_pinch`: the plain wheel zooms, Ctrl + wheel scrolls (`src/disk_usage.rs`, `src/disk_rings.rs`) | |
| The first `hover` over a node that has just started reading `pointer_over` makes `is_hovered` true but `pointer_over` returns `None` until the next move; in a real window moves follow at once. | a harness test of a hover card moves the pointer twice (`the_card_is_shown_over_every_part_of_the_treemap`) | |

### open 5.4.5

| What | Where in Krokiet (workaround) | Status |
|---|---|---|
| On Linux `that_detached` and `that_detached_with_timeout` add `pre_exec(setsid)`, which makes `std::process::Command` use `fork` instead of `posix_spawn`: with 4 GB resident memory a spawn took 141 ms against 1.4 ms (measured), on the window's thread, so opening a file after a big scan froze the window. A detached child needs no `setsid` when its parent outlives it. | `backend::files::launch` takes `open::commands(path)` and spawns them without `pre_exec`, a thread reaps the child | |
