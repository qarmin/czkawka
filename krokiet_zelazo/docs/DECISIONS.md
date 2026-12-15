# Decisions

## General

- Separate cargo workspace, not a member of the czkawka one: an experimental frontend must not slow down or break the builds, lockfile and CI of the other frontends. Cost: its own `Cargo.lock` and `target/`.
- Shares `czkawka_core` by path: one scanning engine, so a fix there reaches every frontend.
- Look 1:1 with Krokiet (sizes, texts, key bindings, screens): the port is judged by what the user sees, and it is the way to find what zelazo lacks.
- zelazo as a path dependency on the sibling checkout `../../zelazo`, never a copy of its sources: framework changes are made in the zelazo repository and recorded in `EXTERNAL_DEPS.md`.
- Newest Symphonia (PR 635) through a patch: tests the fork on a real application; removed when the PR is merged or released.

## Data sources

- Real and mock are chosen at runtime (`--mock`), not by a cargo feature as `BEST_PRACTICES.md` of zelazo suggests: the same binary makes the screenshots and lets anyone try the interface without risk, and the mock data costs only a few kilobytes. The mock never touches the disk.
- TODO decision: a cargo feature that removes the mock from release builds, if it turns out to matter.

## Non-goals

- No Android, no audio playback and no translations in this port until the base is solid (see `TODO.md`).
