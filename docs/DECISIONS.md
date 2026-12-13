# Decisions

## Goals

- Find and remove unnecessary files (duplicates, similar images and videos, empty files and folders, broken files, bad names, and more), fast and without spying: no internet access and no collected statistics.

## Design

- One core library (`czkawka_core`) with several frontends: CLI (automation), Krokiet (Slint GUI, the main one) and Cedinia (touch friendly Android app). The GTK frontend Czkawka is superseded by Krokiet; 12.0 is its last release.
- Results of expensive scans are cached, so the second and further scans are much faster.
- Almost no `unsafe`, minimal runtime and build dependencies, and a portable version, so the app stays easy to run and compile on Linux, Windows, macOS, FreeBSD, x86, ARM and RISC-V.
- `uv.lock` for the Python helpers is deliberately not committed, so every dependency is pinned exactly in `misc/pyproject.toml`.
- `CHANGELOG.md` is maintained by hand by the author, never automatically.
