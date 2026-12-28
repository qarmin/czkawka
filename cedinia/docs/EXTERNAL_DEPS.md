# External dependencies

Problems and pitfalls of external dependencies, each with the place of its workaround in Cedinia. Only what is current is listed: an entry that is fixed upstream or no longer applies is deleted. Nothing is reported upstream without asking the owner. Everything here is about making an Android app on zelazo simpler.

The status is empty while the entry is still to report, and `reported - <link>` (or a short note) once there is more to say.

## To report

### imagia (0.3.0, used through zelazo)

Report at: https://github.com/qarmin/imagia/issues

| What | Where in Cedinia (workaround) | Status |
|---|---|---|
| The codec features do not imply `std`, so zelazo does not build on its own: zelazo crates (zelazo-video, zelazo-svg, ...) depend on `imagia` with `default-features = false` and ask for codec features (`svg`, `avif`, `heif`, `jxl`, `resize`, `raw`, `proc`), each of them needs `std` and none enables it. Inside the zelazo workspace something else switches `std` on; alone, the build stops with "imagia without the `std` feature needs the `alloc` feature" and 75 errors (`cargo check -p zelazo-video` in the zelazo checkout fails the same way). | the zelazo crates ask imagia for `std` themselves (local zelazo checkout); `[patch.crates-io] imagia = { path = "../../imagia" }` stays because zelazo uses functions (`ops::orient_u8`) that the released 0.3.0 lacks | |

## Pitfalls (not bugs)

### zelazo (path dependency on ~/Projekty/Rust/zelazo)

| What | Where in Cedinia (workaround) | Status |
|---|---|---|
| The checkout used as a path dependency was edited (uncommitted changes in `zelazo-test`) and moved between commits while the app was written, which broke its build for a moment. | pin a commit or build from a clean worktree for CI | |

### cargo-apk 0.10

| What | Where in Cedinia (workaround) | Status |
|---|---|---|
| `[workspace]` with `members` in the package manifest is rejected: `cargo apk build` fails with "Did not expect a `[workspace]` at Cargo.toml" when the manifest has `members = ["."]` and `resolver` (a workspace root elsewhere is fine). | the package is a member of the root workspace, built with `cargo apk build -p cedinia` | |
| Only `release` is signed with a configured keystore, every other profile with the debug key, unless `[package.metadata.android.signing.<profile>]` exists. An update over a build signed with another key fails. | the `phone` profile has one, a throwaway key made by `scripts/android_run.sh` into `tmp/android/`; the script reinstalls | |
| A plain `cargo check --target aarch64-linux-android` fails in `blake3` (and any `cc` build script) without `aarch64-linux-android-clang` in the environment. | `cargo apk build` (`just check-android`) sets the toolchain | |

### winit 0.30 and android-activity 0.6 (Android)

| What | Where in Cedinia (workaround) | Status |
|---|---|---|
| No way to leave the event loop from the activity side: winit ignores `MainEvent::Destroy` (it logs "TODO: forward onDestroy") and android-activity's `onDestroy` blocks the Java main thread until `android_main` returns, so finishing the activity (Back, `Activity.finish()`) while the loop runs deadlocks the process and the next launch shows the splash forever. winit also cannot make a second `EventLoop` in a process ("EventLoop can't be recreated") and Android reuses the process. | Back is Escape in zelazo, the app handles it (`src/back.rs`) and quits with `Task::quit`, which ends the loop; `android_main` ends with `process::exit` | |
| `native-activity` has no text input: `set_text_input_state` does nothing and no `InputConnection` exists, so a keyboard that composes (Gboard, all CJK methods) delivers nothing for characters outside the key map (Polish letters, emoji, swiped words; ADB Keyboard's `commitText` typed nothing). | `jni_high::android::text_input` (a dex view with an `InputConnection`), driven by zelazo-shell (`window/soft_text.rs`) | |

### jni-high

| What | Where in Cedinia (workaround) | Status |
|---|---|---|
| `load_dex` needs a dex loader: `InMemoryDexClassLoader` is tried first, then `DexClassLoader`; on GrapheneOS the system may refuse both. | the pickers and the share return an error (no panic), only those features are affected | |
