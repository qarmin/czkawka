# Decisions

## Goals

- Find and remove unnecessary files (duplicates, similar images and videos, empty files and folders, broken files, bad names, and more), fast and without spying: no internet access and no collected statistics.

## Design

- One core library (`czkawka_core`) with several frontends: CLI (automation), Krokiet (Slint GUI, the main one) and Cedinia (touch friendly Android app). The GTK frontend Czkawka is superseded by Krokiet; 12.0 is its last release.
- Results of expensive scans are cached, so the second and further scans are much faster.
- Almost no `unsafe`, minimal runtime and build dependencies, and a portable version, so the app stays easy to run and compile on Linux, Windows, macOS, FreeBSD, x86, ARM and RISC-V.
- `uv.lock` for the Python helpers is deliberately not committed, so every dependency is pinned exactly in `misc/pyproject.toml`.
- Krokiet ends with `process::exit(0)` right after saving the settings: freeing the models and result tables of millions of entries by hand (`Rc` and `Arc` drops) took ~100 ms, and the OS releases the memory of the process anyway.
- `CHANGELOG.md` is maintained by hand by the author, never automatically.
- File Search is a flat list, not a tree: filtering by name is unambiguous, sorting and multi-selection work like in the other tools, and a plain list view stays fast with millions of entries. Folders are rows whose size is the sum of their contents.
- File Search keeps its own flat `EntryTable` instead of reusing `DiskTree`: it needs modification time and cheap full paths per entry, and the tree is shaped for charts. Only the file categories, extension tables and scan helpers are shared with Disk Usage.
- Frontends show the table through a lazy `slint::Model` and a list of filtered indices, not through a `VecModel` of finished rows, so memory and start time do not grow with the number of entries. The filter and sort run in core (rayon) off the UI thread.
- Krokiet and cedinia do not share a GUI helper crate (it would complicate packaging) and core never depends on Slint, so each frontend has its own thin model over the same core API.
- Deleting in File Search never touches entries hidden by the filter, and a selected folder swallows the selected entries inside it, so one confirmation always describes exactly what will be removed.
- CJK text needs a font on machines that have none, but the binaries must stay self-contained and git must stay small: release and CI builds compile the full Noto Sans CJK (SIL OFL, 19.5 MB, downloaded by `misc/download_cjk_font.sh`, never committed) into Krokiet, Cedinia and Krokiet zelazo with the cargo feature `bundled_cjk_font` and `CZKAWKA_CJK_FONT=<path>`. Local builds do not use the feature, so they stay small and use system fonts. Subsets were tried and did not work.
- Krokiet registers the bundled font as a fallback for the Han, Hiragana, Katakana, Hangul and Bopomofo scripts only (`krokiet/src/bundled_font.rs`, Slint `unstable-fontique-012` API), with the family of the UI language first (SC, TC, JP, KR), so the Latin look does not change. `SLINT_FONT_PATH` would replace the generic sans-serif family.
- Names that are not valid UTF-8 (Unix) are kept in one string only: `path_to_text` maps every broken byte to one character U+EF80-U+EFFF and `text_to_path` restores the exact path before any file operation. Storing a `PathBuf` next to the shown text was rejected, because it would double the memory of big result lists. `text_for_display` is used only for the visible cells; `to_string_lossy` is only for messages, never for map keys or paths that are opened later.
