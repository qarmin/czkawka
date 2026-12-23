# External dependencies: problems, workarounds, pitfalls

Only what is current is listed; an entry that is fixed upstream is deleted. Status: to report / reported / pitfall (not a bug). Nothing is reported upstream without asking the owner. Everything here is about making an Android app on zelazo simpler.

## 1. zelazo (path dependency on ~/Projekty/Rust/zelazo)

### 1.1 Local checkout is edited while an app builds
The checkout used as a path dependency had uncommitted edits in `zelazo-test` (a private field read from another module) for a while, and the checkout moved between commits while this app was written, which broke the build of this app for a moment. Pitfall of a path dependency: pin a commit or build from a clean worktree for CI. Status: pitfall.

## 2. cargo-apk 0.10

### 2.1 `[workspace]` with `members` in the package manifest is rejected (a workspace root elsewhere is fine)
`cargo apk build` fails with "Did not expect a `[workspace]` at Cargo.toml" when the manifest has `members = ["."]` and `resolver`; a package that is a member of the root workspace builds with `cargo apk build -p cedinia`. Status: pitfall.

### 2.2 The signing key of a non-release profile
cargo-apk signs only `release` with a configured keystore and every other profile with the debug key unless `[package.metadata.android.signing.<profile>]` exists; the `phone` profile here has one, a throwaway key made by `scripts/android_run.sh` into `tmp/android/`. An update over a build signed with another key fails, so the script reinstalls. Status: pitfall.

### 2.3 Needs the NDK toolchain in the environment
A plain `cargo check --target aarch64-linux-android` fails in `blake3` (and any `cc` build script) without `aarch64-linux-android-clang`; use `cargo apk build` (`just check-android`) which sets the toolchain. Status: pitfall.

## 3. Symphonia and czkawka_core
Same as `krokiet_zelazo/docs/EXTERNAL_DEPS.md` (the fork `all_decoders` listed in `[patch.crates-io]`, every crate of it).

### winit 0.30 on Android: no way to leave the event loop from the activity side
winit ignores `MainEvent::Destroy` (it logs "TODO: forward onDestroy"), and android-activity's `onDestroy` blocks the Java main thread until `android_main` returns. Finishing the activity (Back, `Activity.finish()`) while the loop runs therefore deadlocks the process: the next launch shows the splash forever. Workaround: Back is Escape in zelazo, the app handles it (`src/back.rs`) and quits with `Task::quit` (zelazo), which ends the loop. winit also cannot make a second `EventLoop` in a process ("EventLoop can't be recreated") and Android reuses the process, so `android_main` ends with `process::exit`. Status: pitfall, not a bug of ours.

### jni-high: `load_dex` needs a dex loader (GrapheneOS)
`InMemoryDexClassLoader` is tried first, then `DexClassLoader`; when the system refuses both the pickers and the share return an error (no panic). Only those features are affected. Status: pitfall.

### android-activity 0.6 `native-activity`: no text input
`set_text_input_state` does nothing and no `InputConnection` exists, so a keyboard that composes (Gboard, all CJK methods) delivers nothing for characters outside the key map: Polish letters, emoji and swiped words never reached the field (checked: ADB Keyboard's `commitText` typed nothing). Workaround: `jni_high::android::text_input` (a dex view with an `InputConnection`), driven by zelazo-shell (`window/soft_text.rs`). Status: solved for us, upstream pitfall of NativeActivity.

### zelazo: the painter was rebuilt from scratch on every return to the app (Android)
zelazo-shell `Handler::suspended` used to drop the whole `Gfx` (window, painter, render thread) and `resumed` built it again with `Gfx::new`, including a new wgpu device, so every return showed a gap and the Mali driver logged `setpriority success to 100 : mali-cmar-backend` for the new context. Fixed in the local zelazo checkout (not pushed): the wgpu painter lets go of the surface only (`Painter::suspend`, `Link::suspend`) and `resumed` makes it again on the same device (`Painter::resume`). The CPU and glow painters still go the old way. Status: fixed in the local checkout, to be checked on a phone and pushed by the author.

### imagia: the codec features do not imply `std`, so zelazo does not build on its own
zelazo crates (zelazo-video, zelazo-svg, ...) depend on `imagia` with `default-features = false` and ask for codec features (`svg`, `avif`, `heif`, `jxl`, `resize`, `raw`, `proc`); each of them needs `std`, but none of them enables it. Inside the zelazo workspace something else switches `std` on; in this crate alone the build stops with "imagia without the `std` feature needs the `alloc` feature" and 75 errors (`cargo check -p zelazo-video` in the zelazo checkout fails the same way). Workaround: the zelazo crates now ask imagia for `std` themselves (local zelazo checkout), so this crate needs no direct dependency; `[patch.crates-io] imagia = { path = "../../imagia" }` stays because zelazo uses functions (`ops::orient_u8`) that the released 0.3.0 lacks. Status: to report (the features of imagia should imply `std`), fixed on the zelazo side, pitfall for any other user of imagia.
