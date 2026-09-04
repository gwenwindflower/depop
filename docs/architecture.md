# Architecture

## Data flow

`depop` keeps parsing, selection, detection, and side effects separate:

1. `Cli` parses stackable flags and builds a `SelectionRequest`.
2. `SelectionRequest::resolve` expands the requested groups, defaults to `Synchronizer::ALL` when no inclusion exists, applies exclusions, and rejects an empty set.
3. `resolve_project_root` uses the explicit directory, enclosing Git root, or current directory in that order.
4. `build_sync_plan` inspects `ProjectFiles` and `Executables`, returning commands and notices without starting processes.
5. `execute_sync_plan` reports notices and executes every command from the project root. `CommandRunner` isolates process behavior for tests.

The `ProjectFiles`, `Executables`, and `CommandRunner` boundaries keep selection and detection tests independent from the host machine.

## Detection rules

### Python

`uv sync` applies when `uv.lock` exists or `pyproject.toml` contains a dependency-bearing `[project]`, `[tool.uv]`, or `[dependency-groups]` table. A tool-only `pyproject.toml` does not establish a Python project. A standalone `requirements.txt` plans `uv venv` followed by `uv pip install -r requirements.txt`.

### TypeScript and JavaScript

Deno manifests plan `deno install` independently. A `package.json` project resolves one Node installer:

| Project evidence | Eligible installers, in preference order |
| --- | --- |
| `packageManager: bun` or bun lockfile | bun |
| `packageManager: npm` or `package-lock.json` | npm |
| `packageManager: pnpm` or `packageManager: aube` | aube, pnpm |
| No declaration or recognized lockfile | aube, pnpm |
| Unsupported `packageManager` value | aube, pnpm, with a notice |
| Yarn declaration or lockfile | none, with a notice |

Selection filters the eligible list, then PATH availability chooses the first installed candidate. npm never joins the generic fallback list.

### Rust and Go

`Cargo.toml` plans `cargo fetch`. `go.mod` plans `go mod download`.

## Shell completions

`depop completions <shell>` writes a clap_complete script for bash, zsh, fish, elvish, or powershell to stdout. Selection flags are hidden in help, and clap_complete omits hidden args, so `Cli::write_completions` clears `hide` on every arg before generating. The built-in `help` subcommand is disabled to keep the surface to flags, a directory, and `completions`.

## Adding a synchronizer

Keep each addition visible across the same narrow surfaces:

1. Add the leaf to `Synchronizer`, `Synchronizer::ALL`, and `Synchronizer::executable`.
2. Add matching inclusion and exclusion flags and mappings in `cli.rs`, plus a `SELECTIONS_HELP` row with the same wording as the flag doc comments.
3. Add it to each applicable `Language::synchronizers` group.
4. Express detection as plan construction in `plan.rs`; share `CommandSpec` and the existing host abstractions.
5. Cover default selection, leaf opt-in, group expansion, exclusion, manifest detection, unavailable executables, and fallback order where applicable.

Keep synchronizers declarative where detection is a single manifest-to-command mapping. Use a focused planning function where candidates share a manifest or require ordered fallback logic.
