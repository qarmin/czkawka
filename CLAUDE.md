# Czkawka

Cargo workspace (edition 2024) of a file cleaner with many scanning tools: duplicates, similar images/videos/music, empty files and folders, broken files, bad names/extensions, big files, EXIF remover, video optimizer, disk usage. Everything (code, comments, docs, commits) is in **English**.

| Crate | Role |
|-------|------|
| `czkawka_core` | scanning engine shared by all frontends, no UI |
| `czkawka_cli` | command-line frontend |
| `krokiet` | primary desktop GUI (zelazo) |
| `cedinia` | Android / mobile GUI (zelazo) |
| `czkawka_gui` | old GTK4 GUI, maintenance mode only |
| `tool_crates/` | crates used mainly by Czkawka and kept here instead of in separate repositories (`file_fixer`, own cargo workspace excluded from the root one) |
| `misc/` | Python helper scripts (translations, checks), managed with `uv` |

Each crate has its own `CLAUDE.md` (short) and `docs/ARCHITECTURE.md` (details).

## Non-negotiable goals

1. **Performance first**: rayon parallelism, efficient algorithms, no needless allocations or copies in hot paths.
2. **Minimal non-Rust dependencies**: prefer pure-Rust crates; a native library only behind an optional Cargo feature so the default build stays pure Rust.

## Git rules

- Every commit created by an AI starts its title with `[AI] ` (e.g. `[AI] Fix crash when scanning empty directories`). Every MR/PR opened by an AI has `[AI] ` at the start of both title and description.
- Start a branch from the latest `origin/master` (`git fetch origin`, `git switch -c <name> origin/master`). Never stack it on another unmerged PR/MR branch; if a change depends on one, say so and ask.
- Never edit `CHANGELOG.md` automatically; the author maintains it by hand.

## Quality gate

After any coding task run `just fix` and resolve everything it reports; it must pass before an MR. It replaces fancy dashes with `-`, formats and type-checks the Python in `misc/`, runs `misc/run_checks.sh` (unused translations), formats Rust (`cargo +nightly fmt`, `cargo fmt`) and runs `cargo clippy --fix --all-features --all-targets`. Output on stderr or a non-zero exit means the code is not ready. `just clip` additionally checks the single renderer builds of Krokiet (`--no-default-features --features wgpu` and `glow`).

Code style (formatting, lints, error handling, performance hints): `docs/CODE_STYLE.md`. Clippy is `pedantic` + `nursery`; suppress locally only with `#[expect(lint, reason = "...")]`.

## i18n

Fluent `.ftl` files, English is the source. Edit only `i18n/en/*.ftl` (`krokiet.ftl`, `cedinia.ftl`, `czkawka_core.ftl`); other languages are managed in Crowdin and overwritten on `just unpack_translations`. Core uses the `flc!` macro; krokiet and cedinia (zelazo) embed their `.ftl` files themselves (`krokiet/widgets/src/i18n.rs`, `cedinia/src/i18n.rs`).

## Useful commands

`just run krokiet`, `just runr krokiet` (fast_release), `just fix`, `just krokiet <recipe>` (recipes of the crate: `shot`, `test`, `perf`, `capture`, `screens`), `just translate`, `just android`. Build profiles: `release`, `fast_release` (quick iteration), `rdebug` (profiling), `fastest` (benchmarks), `fastci`.

## Docs

- `README.md` what the project is, installation, links.
- `CHANGELOG.md` release notes (hand maintained).
- `instructions/` published user manuals (`INSTRUCTION*.md`, `FAQ.md`, `TRANSLATIONS.md`); update when behaviour changes.
- `docs/ARCHITECTURE.md` workspace split and data flow; read before changing the structure.
- `docs/CODE_STYLE.md` Rust style, lints, error handling, auto-vectorization and performance hints; read before writing code.
- `docs/DECISIONS.md` design decisions, non-goals, open questions; read before changing the design.
- `docs/EXTERNAL_DEPS.md` gaps and pitfalls in audia, vidia and imagia; read before touching the video, audio or image code paths.
- `docs/TODO.md` what is missing or to verify; update in the same commit as the work.
- `<crate>/docs/ARCHITECTURE.md` per-crate details, linked from each crate's `CLAUDE.md`.
- `misc/` helper scripts (`ruff`, `pyrefly`, config in `misc/pyproject.toml`).
