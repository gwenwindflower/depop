use clap::{CommandFactory, Parser, error::ErrorKind};
use depop::cli::{Cli, Command};
use depop::execute::{SystemExecutables, execute_sync_plan};
use depop::plan::build_sync_plan;
use depop::project::{Project, resolve_project_root};

fn main() {
    let cli = Cli::parse();
    if let Some(Command::Completions { shell }) = cli.command {
        Cli::write_completions(shell, &mut std::io::stdout());
        return;
    }
    let selected = cli.selected_synchronizers().unwrap_or_else(|error| {
        Cli::command()
            .error(ErrorKind::InvalidValue, error.to_string())
            .exit()
    });
    let root = resolve_project_root(cli.directory.as_deref())
        .unwrap_or_else(|error| Cli::command().error(ErrorKind::InvalidValue, error).exit());
    let project = Project::new(root);
    let plan = build_sync_plan(&project, &selected, &SystemExecutables);
    let exit_code = execute_sync_plan(plan, project.root(), cli.dry_run, cli.strict);
    std::process::exit(exit_code);
}
