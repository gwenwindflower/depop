use crate::plan::{Executables, SyncPlan};
use std::path::Path;
use std::process::Command;

pub struct SystemExecutables;

impl Executables for SystemExecutables {
    fn available(&self, executable: &str) -> bool {
        let Some(path) = std::env::var_os("PATH") else {
            return false;
        };

        std::env::split_paths(&path)
            .map(|directory| directory.join(executable))
            .any(|candidate| is_executable(&candidate))
    }
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;

    path.metadata()
        .map(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

pub trait CommandRunner {
    fn run(&self, program: &str, args: &[&str], root: &Path) -> Result<(), String>;
}

pub struct SystemCommandRunner;

impl CommandRunner for SystemCommandRunner {
    fn run(&self, program: &str, args: &[&str], root: &Path) -> Result<(), String> {
        let status = Command::new(program)
            .args(args)
            .current_dir(root)
            .status()
            .map_err(|error| error.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("exited with {status}"))
        }
    }
}

pub fn execute_sync_plan(plan: SyncPlan, root: &Path, dry_run: bool, strict: bool) -> i32 {
    execute_sync_plan_with(&SystemCommandRunner, plan, root, dry_run, strict)
}

fn execute_sync_plan_with(
    runner: &impl CommandRunner,
    plan: SyncPlan,
    root: &Path,
    dry_run: bool,
    strict: bool,
) -> i32 {
    for notice in plan.notices {
        eprintln!("[depop] {notice}");
    }

    let mut failed = false;
    for command in plan.commands {
        if dry_run {
            println!("{}: {}", command.label, command.display());
            continue;
        }

        eprintln!("[depop] {}: {}", command.label, command.display());
        if let Err(error) = runner.run(command.program, &command.args, root) {
            failed = true;
            eprintln!(
                "[depop] {} failed ({}): {error}",
                command.label,
                command.display()
            );
        }
    }

    i32::from(failed && strict)
}

#[cfg(test)]
mod tests {
    use super::{CommandRunner, execute_sync_plan_with};
    use crate::command::CommandSpec;
    use crate::plan::SyncPlan;
    use std::cell::Cell;
    use std::path::Path;

    struct FailingRunner {
        calls: Cell<usize>,
    }

    impl CommandRunner for FailingRunner {
        fn run(&self, _program: &str, _args: &[&str], _root: &Path) -> Result<(), String> {
            self.calls.set(self.calls.get() + 1);
            Err("fixture failure".into())
        }
    }

    fn two_command_plan() -> SyncPlan {
        SyncPlan {
            commands: vec![
                CommandSpec::new("first", "first", []),
                CommandSpec::new("second", "second", []),
            ],
            notices: Vec::new(),
        }
    }

    #[test]
    fn failures_do_not_stop_later_commands_and_strict_returns_nonzero() {
        let runner = FailingRunner {
            calls: Cell::new(0),
        };

        let exit_code =
            execute_sync_plan_with(&runner, two_command_plan(), Path::new("."), false, true);

        assert_eq!(runner.calls.get(), 2);
        assert_eq!(exit_code, 1);
    }

    #[test]
    fn failures_are_nonfatal_without_strict() {
        let runner = FailingRunner {
            calls: Cell::new(0),
        };

        let exit_code =
            execute_sync_plan_with(&runner, two_command_plan(), Path::new("."), false, false);

        assert_eq!(exit_code, 0);
    }

    #[test]
    fn dry_run_does_not_start_processes() {
        let runner = FailingRunner {
            calls: Cell::new(0),
        };

        let exit_code =
            execute_sync_plan_with(&runner, two_command_plan(), Path::new("."), true, true);

        assert_eq!(runner.calls.get(), 0);
        assert_eq!(exit_code, 0);
    }
}
