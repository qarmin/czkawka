# External dependencies: problems, workarounds, pitfalls

Status: to report / reported / pitfall (not a bug). Nothing is reported upstream without asking the owner. Fixed problems are removed from this file.

zelazo (git dependency, branch `master`) has no open problems here: `just update-zelazo` moves the locked revision and `just check-deps` verifies the build.

## 1. Symphonia (PR 635, branch `all_decoders` of qarmin/Symphonia, 0.6.1)

### 1.1 Every crate of the workspace must be listed in `[patch.crates-io]`
Patching only `symphonia` keeps the codecs (`symphonia-codec-opus` and others) from the registry, so they are missing or duplicated; patching only the new crates leaves `symphonia` itself on crates.io and cargo warns "patch ... was not used in the crate graph" for each of them. Workaround: the full list in `Cargo.toml`. Status: pitfall.

### 1.2 `czkawka_core` does not know the new formats
`czkawka_core/src/common/consts.rs` lists the audio extensions by hand (comment: "features = all"), so files that only the fork can decode (opus, wavpack, ape, tta, ac3, ...) are not even collected by Similar Music and Broken Files. Workaround: none yet, see `docs/TODO.md` (needs a change in `czkawka_core`, shared with the other frontends). Status: to do here.

### 1.3 `rodio` 0.23 depends on Symphonia 0.5
The audio player of Krokiet would use the registry 0.5 line next to the patched 0.6 one (two copies of every codec). This port has no audio playback yet. Status: pitfall.

## 2. cargo

### 2.1 A `[patch]` of a path dependency's crates-io dependencies has to be in the root manifest
`czkawka_core` is a path dependency, so the Symphonia patch cannot live in `czkawka_core/Cargo.toml` (patches there are ignored); it is in `krokiet_zelazo/Cargo.toml`. Status: pitfall.

## 3. Other crates

### 3.1 `open::that_detached` forks the whole process
open 5.4.5 on Linux: `that_detached` and `that_detached_with_timeout` add `pre_exec(setsid)`, and a `pre_exec` makes `std::process::Command` use `fork` instead of `posix_spawn`. With a process of 4 GB resident memory a spawn took 141 ms against 1.4 ms without `pre_exec` (measured), on the window's thread, so opening a file after a big scan froze the window. Workaround: `backend::files::launch` takes `open::commands(path)` and spawns them itself without `pre_exec`, a thread reaps the child. Status: pitfall (a detached child needs no `setsid` when its parent outlives it).
