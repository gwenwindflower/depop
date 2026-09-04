use crate::selection::{Language, SelectionError, SelectionRequest, Synchronizer};
use clap::{Args, CommandFactory, Parser, Subcommand, ValueHint};
use clap_complete::Shell;
use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;

const SELECTIONS_HELP: &str = concat!(
    "Selections:\n",
    "      --[no-]python      Sync Python dependencies\n",
    "      --[no-]typescript  Sync TypeScript and JavaScript dependencies\n",
    "      --[no-]rust        Sync Rust dependencies\n",
    "      --[no-]uv          Sync uv\n",
    "      --[no-]deno        Sync deno\n",
    "      --[no-]bun         Sync bun\n",
    "      --[no-]aube        Sync aube\n",
    "      --[no-]pnpm        Sync pnpm\n",
    "      --[no-]npm         Sync npm when established by package.json or package-lock.json\n",
    "      --[no-]cargo       Sync Cargo dependencies\n",
    "      --[no-]go          Sync Go modules",
);

#[derive(Debug, Parser)]
#[command(
    name = "depop",
    version,
    about = "Detect and sync every dependency ecosystem in a project",
    long_about = "Detect project manifests and sync their dependencies. By default every supported synchronizer is eligible. Any inclusion flag switches to opt-in selection; exclusion flags are applied last.",
    after_help = SELECTIONS_HELP,
    disable_help_subcommand = true
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,

    /// Print the commands without running them
    #[arg(long)]
    pub dry_run: bool,

    /// Exit non-zero when any sync command fails
    #[arg(long)]
    pub strict: bool,

    #[command(flatten)]
    include: IncludeFlags,

    #[command(flatten)]
    exclude: ExcludeFlags,

    /// Project directory; defaults to the enclosing Git root or current directory
    #[arg(value_name = "DIRECTORY", value_hint = ValueHint::DirPath)]
    pub directory: Option<PathBuf>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Print a shell completion script to stdout
    Completions {
        #[arg(value_name = "SHELL")]
        shell: Shell,
    },
}

impl Cli {
    pub fn write_completions(shell: Shell, out: &mut impl io::Write) {
        let mut command = Self::command().mut_args(|arg| arg.hide(false));
        clap_complete::generate(shell, &mut command, "depop", out);
    }

    pub fn selected_synchronizers(&self) -> Result<BTreeSet<Synchronizer>, SelectionError> {
        let mut request = SelectionRequest::default();
        self.include.apply(&mut request);
        self.exclude.apply(&mut request);
        request.resolve()
    }
}

#[derive(Args, Debug)]
struct IncludeFlags {
    /// Sync Python dependencies
    #[arg(long, hide = true)]
    python: bool,

    /// Sync TypeScript and JavaScript dependencies
    #[arg(long, hide = true)]
    typescript: bool,

    /// Sync Rust dependencies
    #[arg(long, hide = true)]
    rust: bool,

    /// Sync uv
    #[arg(long, hide = true)]
    uv: bool,

    /// Sync deno
    #[arg(long, hide = true)]
    deno: bool,

    /// Sync bun
    #[arg(long, hide = true)]
    bun: bool,

    /// Sync aube
    #[arg(long, hide = true)]
    aube: bool,

    /// Sync pnpm
    #[arg(long, hide = true)]
    pnpm: bool,

    /// Sync npm when established by package.json or package-lock.json
    #[arg(long, hide = true)]
    npm: bool,

    /// Sync Cargo dependencies
    #[arg(long, hide = true)]
    cargo: bool,

    /// Sync Go modules
    #[arg(long, hide = true)]
    go: bool,
}

impl IncludeFlags {
    fn apply(&self, request: &mut SelectionRequest) {
        for (enabled, language) in [
            (self.python, Language::Python),
            (self.typescript, Language::TypeScript),
            (self.rust, Language::Rust),
        ] {
            if enabled {
                request.include_language(language);
            }
        }
        for (enabled, synchronizer) in self.synchronizers() {
            if enabled {
                request.include(synchronizer);
            }
        }
    }

    fn synchronizers(&self) -> [(bool, Synchronizer); 8] {
        [
            (self.uv, Synchronizer::Uv),
            (self.deno, Synchronizer::Deno),
            (self.bun, Synchronizer::Bun),
            (self.aube, Synchronizer::Aube),
            (self.pnpm, Synchronizer::Pnpm),
            (self.npm, Synchronizer::Npm),
            (self.cargo, Synchronizer::Cargo),
            (self.go, Synchronizer::Go),
        ]
    }
}

#[derive(Args, Debug)]
struct ExcludeFlags {
    /// Skip Python dependencies
    #[arg(long, hide = true)]
    no_python: bool,

    /// Skip TypeScript and JavaScript dependencies
    #[arg(long, hide = true)]
    no_typescript: bool,

    /// Skip Rust dependencies
    #[arg(long, hide = true)]
    no_rust: bool,

    /// Skip uv
    #[arg(long, hide = true)]
    no_uv: bool,

    /// Skip deno
    #[arg(long, hide = true)]
    no_deno: bool,

    /// Skip bun
    #[arg(long, hide = true)]
    no_bun: bool,

    /// Skip aube
    #[arg(long, hide = true)]
    no_aube: bool,

    /// Skip pnpm
    #[arg(long, hide = true)]
    no_pnpm: bool,

    /// Skip npm
    #[arg(long, hide = true)]
    no_npm: bool,

    /// Skip Cargo dependencies
    #[arg(long, hide = true)]
    no_cargo: bool,

    /// Skip Go modules
    #[arg(long, hide = true)]
    no_go: bool,
}

impl ExcludeFlags {
    fn apply(&self, request: &mut SelectionRequest) {
        for (enabled, language) in [
            (self.no_python, Language::Python),
            (self.no_typescript, Language::TypeScript),
            (self.no_rust, Language::Rust),
        ] {
            if enabled {
                request.exclude_language(language);
            }
        }
        for (enabled, synchronizer) in self.synchronizers() {
            if enabled {
                request.exclude(synchronizer);
            }
        }
    }

    fn synchronizers(&self) -> [(bool, Synchronizer); 8] {
        [
            (self.no_uv, Synchronizer::Uv),
            (self.no_deno, Synchronizer::Deno),
            (self.no_bun, Synchronizer::Bun),
            (self.no_aube, Synchronizer::Aube),
            (self.no_pnpm, Synchronizer::Pnpm),
            (self.no_npm, Synchronizer::Npm),
            (self.no_cargo, Synchronizer::Cargo),
            (self.no_go, Synchronizer::Go),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::Cli;
    use crate::selection::Synchronizer;
    use clap::{CommandFactory, Parser};
    use std::collections::BTreeSet;

    fn set(items: impl IntoIterator<Item = Synchronizer>) -> BTreeSet<Synchronizer> {
        items.into_iter().collect()
    }

    #[test]
    fn help_presents_selection_flags_as_compact_boolean_options() {
        let help = Cli::command().render_help().to_string();
        let long_help = Cli::command().render_long_help().to_string();

        for output in [help, long_help] {
            let selections = output.split_once("Selections:\n").unwrap().1;

            assert_eq!(
                selections,
                concat!(
                    "      --[no-]python      Sync Python dependencies\n",
                    "      --[no-]typescript  Sync TypeScript and JavaScript dependencies\n",
                    "      --[no-]rust        Sync Rust dependencies\n",
                    "      --[no-]uv          Sync uv\n",
                    "      --[no-]deno        Sync deno\n",
                    "      --[no-]bun         Sync bun\n",
                    "      --[no-]aube        Sync aube\n",
                    "      --[no-]pnpm        Sync pnpm\n",
                    "      --[no-]npm         Sync npm when established by package.json or package-lock.json\n",
                    "      --[no-]cargo       Sync Cargo dependencies\n",
                    "      --[no-]go          Sync Go modules\n",
                )
            );
            assert!(!output.contains("Include:"));
            assert!(!output.contains("Exclude:"));
        }
    }

    #[test]
    fn leaf_inclusions_stack() {
        let cli = Cli::try_parse_from(["depop", "--cargo", "--uv"]).unwrap();

        assert_eq!(
            cli.selected_synchronizers().unwrap(),
            set([Synchronizer::Cargo, Synchronizer::Uv])
        );
    }

    #[test]
    fn language_inclusion_expands_before_leaf_exclusion() {
        let cli = Cli::try_parse_from(["depop", "--typescript", "--no-npm"]).unwrap();

        assert_eq!(
            cli.selected_synchronizers().unwrap(),
            set([
                Synchronizer::Aube,
                Synchronizer::Bun,
                Synchronizer::Deno,
                Synchronizer::Pnpm,
            ])
        );
    }

    #[test]
    fn contradictory_flags_produce_selection_error() {
        let cli = Cli::try_parse_from(["depop", "--cargo", "--no-cargo"]).unwrap();

        assert_eq!(
            cli.selected_synchronizers().unwrap_err().to_string(),
            "no synchronizers selected; the inclusion and exclusion flags cancel each other out"
        );
    }
}
