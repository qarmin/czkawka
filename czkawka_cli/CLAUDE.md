# czkawka_cli

Thin command-line wrapper around `czkawka_core`: argument parsing (clap), thread orchestration, progress rendering, result output. No scanning logic here.

- One subcommand per tool; shared options in `CommonCliItems`.
- Cancellation via Ctrl+C sets the core stop flag.
- User manual: `../instructions/INSTRUCTION_CLI.md` (update it when flags change).

Read `docs/ARCHITECTURE.md` (execution model, dispatcher pattern, output formats) before larger changes. Workspace rules: `../CLAUDE.md`.
