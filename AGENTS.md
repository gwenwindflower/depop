# depop Agent Guidance

`depop` is a small Rust CLI that detects dependency ecosystems in a project and synchronizes them. Its primary workflow is preparing a fresh worktree after worktrunk copies ignored files, so predictable selection, readable output, and hook-safe failure handling take priority.

## Behavioral contracts

- With no selection flags, every synchronizer is eligible. Any inclusion flag switches selection to opt-in; exclusions subtract last; an empty result is a usage error.
- Language flags expand to synchronizer sets. Keep leaf flags independently composable with language flags.
- Plan at most one Node package-manager command for `package.json`. A pinned `packageManager` leads its candidate list; its drop-in alternative (`Synchronizer::drop_in_alternatives`, aube and pnpm today) stands in only when the pinned manager is deselected or not on PATH. Unpinned projects prefer aube, then pnpm; npm is eligible only when `packageManager` or `package-lock.json` establishes it.
- Model any runtime with interchangeable package managers (Python, Ruby) the same way: declare the drop-in relation on `Synchronizer`, and let the pinned manager, selection, then PATH decide in that order.
- Selection flags are hidden from `--help` and rendered only through `SELECTIONS_HELP`. `Cli::write_completions` unhides them because clap_complete skips hidden args, and their doc comments become completion descriptions, so keep the comments and the table saying the same thing.
- Deno detection is independent from `package.json`, so a project may plan both Deno and Node commands.
- Run every planned command even when one fails. Failures affect the exit code only under `--strict`; `--dry-run` never starts a process.
- A project with no recognized manifest is a silent success.

## Structure

- `src/cli.rs`: Clap arguments, the `completions <shell>` subcommand, and translation from flags to a selection request.
- `src/selection.rs`: synchronizer registry, language groups, and set resolution.
- `src/plan.rs`: manifest detection and pure sync-plan construction.
- `src/project.rs`: project-root resolution and filesystem abstraction.
- `src/command.rs`: command representation and display.
- `src/execute.rs`: executable lookup, process execution, and failure policy.
- `tests/dry_run.rs`: end-to-end CLI, PATH, detection, and rendering coverage.

## Verification

Run `cargo fmt`, `cargo test`, and `cargo clippy --all-targets --all-features -- -D warnings` (`.aliases` bundles these as `fct`) for material behavior changes. Add focused planner fixtures for detection and fallback rules; reserve end-to-end tests for behavior crossing CLI, filesystem, PATH, and execution boundaries.

## Deeper context

- `docs/architecture.md` — load when changing selection semantics, adding a synchronizer or language group, or modifying detection and execution flow.
