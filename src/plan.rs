use crate::command::CommandSpec;
use crate::project::ProjectFiles;
use crate::selection::Synchronizer;
use std::collections::BTreeSet;

pub trait Executables {
    fn available(&self, executable: &str) -> bool;
}

#[derive(Default, Debug, Eq, PartialEq)]
pub struct SyncPlan {
    pub commands: Vec<CommandSpec>,
    pub notices: Vec<String>,
}

pub fn build_sync_plan(
    project: &impl ProjectFiles,
    selected: &BTreeSet<Synchronizer>,
    executables: &impl Executables,
) -> SyncPlan {
    let mut plan = SyncPlan::default();
    plan_python(&mut plan, project, selected, executables);
    plan_typescript(&mut plan, project, selected, executables);
    for sync in [
        ManifestSync {
            manifest: "Cargo.toml",
            synchronizer: Synchronizer::Cargo,
            label: "rust",
            args: &["fetch"],
        },
        ManifestSync {
            manifest: "go.mod",
            synchronizer: Synchronizer::Go,
            label: "go",
            args: &["mod", "download"],
        },
    ] {
        plan_manifest_command(&mut plan, project, selected, executables, sync);
    }
    plan
}

fn plan_python(
    plan: &mut SyncPlan,
    project: &impl ProjectFiles,
    selected: &BTreeSet<Synchronizer>,
    executables: &impl Executables,
) {
    if !selected.contains(&Synchronizer::Uv) {
        return;
    }

    let is_uv_project = project.exists("uv.lock") || declares_python_project(project);
    let has_requirements = project.exists("requirements.txt");
    if !is_uv_project && !has_requirements {
        return;
    }
    if !executables.available("uv") {
        plan.notices.push("skipping python: uv not on PATH".into());
        return;
    }

    if is_uv_project {
        plan.commands
            .push(CommandSpec::new("python", "uv", ["sync"]));
    } else {
        plan.commands
            .push(CommandSpec::new("python", "uv", ["venv"]));
        plan.commands.push(CommandSpec::new(
            "python",
            "uv",
            ["pip", "install", "-r", "requirements.txt"],
        ));
    }
}

fn declares_python_project(project: &impl ProjectFiles) -> bool {
    let Ok(pyproject) = project.read("pyproject.toml") else {
        return false;
    };

    pyproject.lines().map(str::trim).any(|line| {
        matches!(line, "[project]" | "[tool.uv]" | "[dependency-groups]")
            || line.starts_with("[project.")
            || line.starts_with("[tool.uv.")
            || line.starts_with("[dependency-groups.")
    })
}

fn plan_typescript(
    plan: &mut SyncPlan,
    project: &impl ProjectFiles,
    selected: &BTreeSet<Synchronizer>,
    executables: &impl Executables,
) {
    let has_deno_manifest = ["deno.json", "deno.jsonc", "deno.lock"]
        .into_iter()
        .any(|path| project.exists(path));
    if has_deno_manifest && selected.contains(&Synchronizer::Deno) {
        if executables.available("deno") {
            plan.commands
                .push(CommandSpec::new("deno", "deno", ["install"]));
        } else {
            plan.notices.push("skipping deno: deno not on PATH".into());
        }
    }

    if !project.exists("package.json") {
        return;
    }

    let candidates = node_candidates(plan, project);
    let selected_candidates: Vec<_> = candidates
        .iter()
        .copied()
        .filter(|candidate| selected.contains(candidate))
        .collect();

    if selected_candidates.is_empty() {
        let node_synchronizer_selected = [
            Synchronizer::Aube,
            Synchronizer::Bun,
            Synchronizer::Npm,
            Synchronizer::Pnpm,
        ]
        .into_iter()
        .any(|candidate| selected.contains(&candidate));
        if !candidates.is_empty() && node_synchronizer_selected {
            plan.notices
                .push("skipping node: no selected synchronizer matches this project".into());
        }
        return;
    }

    if let Some(synchronizer) = selected_candidates
        .iter()
        .find(|candidate| executables.available(candidate.executable()))
    {
        plan.commands.push(CommandSpec::new(
            "node",
            synchronizer.executable(),
            ["install"],
        ));
        return;
    }

    let names = selected_candidates
        .iter()
        .map(|candidate| candidate.executable())
        .collect::<Vec<_>>()
        .join(", ");
    plan.notices
        .push(format!("skipping node: none of [{names}] on PATH"));
}

fn node_candidates(plan: &mut SyncPlan, project: &impl ProjectFiles) -> Vec<Synchronizer> {
    if let Some(manager) = package_manager_field(plan, project) {
        let pinned = match manager.as_str() {
            "aube" => Synchronizer::Aube,
            "bun" => Synchronizer::Bun,
            "npm" => Synchronizer::Npm,
            "pnpm" => Synchronizer::Pnpm,
            "yarn" => {
                plan.notices
                    .push("skipping node: yarn projects are not supported".into());
                return Vec::new();
            }
            _ => {
                plan.notices.push(format!(
                    "unrecognized packageManager '{manager}'; trying aube, then pnpm"
                ));
                return UNPINNED_NODE_CANDIDATES.to_vec();
            }
        };
        return pinned.with_drop_in_alternatives();
    }

    if project.exists("bun.lock") || project.exists("bun.lockb") {
        vec![Synchronizer::Bun]
    } else if project.exists("yarn.lock") {
        plan.notices
            .push("skipping node: yarn projects are not supported".into());
        Vec::new()
    } else if project.exists("package-lock.json") {
        vec![Synchronizer::Npm]
    } else {
        UNPINNED_NODE_CANDIDATES.to_vec()
    }
}

const UNPINNED_NODE_CANDIDATES: [Synchronizer; 2] = [Synchronizer::Aube, Synchronizer::Pnpm];

fn package_manager_field(plan: &mut SyncPlan, project: &impl ProjectFiles) -> Option<String> {
    let Ok(package_json) = project.read("package.json") else {
        plan.notices
            .push("could not read package.json; trying aube, then pnpm".into());
        return None;
    };
    let parsed: serde_json::Value = match serde_json::from_str(&package_json) {
        Ok(value) => value,
        Err(error) => {
            plan.notices.push(format!(
                "could not parse package.json ({error}); trying aube, then pnpm"
            ));
            return None;
        }
    };

    parsed
        .get("packageManager")
        .and_then(serde_json::Value::as_str)
        .and_then(|value| value.split('@').next())
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

struct ManifestSync {
    manifest: &'static str,
    synchronizer: Synchronizer,
    label: &'static str,
    args: &'static [&'static str],
}

fn plan_manifest_command(
    plan: &mut SyncPlan,
    project: &impl ProjectFiles,
    selected: &BTreeSet<Synchronizer>,
    executables: &impl Executables,
    sync: ManifestSync,
) {
    if !project.exists(sync.manifest) || !selected.contains(&sync.synchronizer) {
        return;
    }
    if executables.available(sync.synchronizer.executable()) {
        plan.commands.push(CommandSpec::new(
            sync.label,
            sync.synchronizer.executable(),
            sync.args.iter().copied(),
        ));
    } else {
        plan.notices.push(format!(
            "skipping {}: {} not on PATH",
            sync.label,
            sync.synchronizer.executable()
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::{Executables, build_sync_plan};
    use crate::command::CommandSpec;
    use crate::project::ProjectFiles;
    use crate::selection::Synchronizer;
    use std::collections::{BTreeSet, HashMap, HashSet};
    use std::io;

    #[derive(Default)]
    struct Fixture {
        files: HashMap<String, String>,
        executables: HashSet<String>,
    }

    impl Fixture {
        fn file(mut self, path: &str, contents: &str) -> Self {
            self.files.insert(path.into(), contents.into());
            self
        }

        fn executable(mut self, name: &str) -> Self {
            self.executables.insert(name.into());
            self
        }
    }

    impl ProjectFiles for Fixture {
        fn exists(&self, path: &str) -> bool {
            self.files.contains_key(path)
        }

        fn read(&self, path: &str) -> io::Result<String> {
            self.files
                .get(path)
                .cloned()
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
        }
    }

    impl Executables for Fixture {
        fn available(&self, executable: &str) -> bool {
            self.executables.contains(executable)
        }
    }

    fn selected(items: impl IntoIterator<Item = Synchronizer>) -> BTreeSet<Synchronizer> {
        items.into_iter().collect()
    }

    #[test]
    fn plans_every_detected_ecosystem() {
        let fixture = Fixture::default()
            .file("pyproject.toml", "[project]\nname = 'polyglot'")
            .file("deno.json", "{}")
            .file("package.json", "{}")
            .file("Cargo.toml", "[package]")
            .file("go.mod", "module example.com/polyglot")
            .executable("uv")
            .executable("deno")
            .executable("aube")
            .executable("cargo")
            .executable("go");

        let plan = build_sync_plan(&fixture, &selected(Synchronizer::ALL), &fixture);

        assert_eq!(
            plan.commands,
            vec![
                CommandSpec::new("python", "uv", ["sync"]),
                CommandSpec::new("deno", "deno", ["install"]),
                CommandSpec::new("node", "aube", ["install"]),
                CommandSpec::new("rust", "cargo", ["fetch"]),
                CommandSpec::new("go", "go", ["mod", "download"]),
            ]
        );
    }

    #[test]
    fn unpinned_package_json_falls_back_to_pnpm_but_not_npm() {
        let fixture = Fixture::default()
            .file("package.json", "{}")
            .executable("pnpm")
            .executable("npm");

        let plan = build_sync_plan(&fixture, &selected(Synchronizer::ALL), &fixture);

        assert_eq!(
            plan.commands,
            vec![CommandSpec::new("node", "pnpm", ["install"])]
        );
    }

    #[test]
    fn package_lock_establishes_npm() {
        let fixture = Fixture::default()
            .file("package.json", "{}")
            .file("package-lock.json", "{}")
            .executable("npm");

        let plan = build_sync_plan(&fixture, &selected(Synchronizer::ALL), &fixture);

        assert_eq!(
            plan.commands,
            vec![CommandSpec::new("node", "npm", ["install"])]
        );
    }

    #[test]
    fn pinned_pnpm_is_honored_over_aube() {
        let fixture = Fixture::default()
            .file("package.json", r#"{"packageManager":"pnpm@10.0.0"}"#)
            .executable("aube")
            .executable("pnpm");

        let plan = build_sync_plan(&fixture, &selected(Synchronizer::ALL), &fixture);

        assert_eq!(
            plan.commands,
            vec![CommandSpec::new("node", "pnpm", ["install"])]
        );
    }

    #[test]
    fn pinned_aube_is_honored_over_pnpm() {
        let fixture = Fixture::default()
            .file("package.json", r#"{"packageManager":"aube@0.3.0"}"#)
            .executable("aube")
            .executable("pnpm");

        let plan = build_sync_plan(&fixture, &selected(Synchronizer::ALL), &fixture);

        assert_eq!(
            plan.commands,
            vec![CommandSpec::new("node", "aube", ["install"])]
        );
    }

    #[test]
    fn deselected_pinned_manager_yields_to_its_drop_in() {
        let fixture = Fixture::default()
            .file("package.json", r#"{"packageManager":"pnpm@10.0.0"}"#)
            .executable("aube")
            .executable("pnpm");
        let without_pnpm = selected(
            Synchronizer::ALL
                .into_iter()
                .filter(|synchronizer| *synchronizer != Synchronizer::Pnpm),
        );

        let plan = build_sync_plan(&fixture, &without_pnpm, &fixture);

        assert_eq!(
            plan.commands,
            vec![CommandSpec::new("node", "aube", ["install"])]
        );
    }

    #[test]
    fn missing_pinned_manager_yields_to_its_drop_in() {
        let fixture = Fixture::default()
            .file("package.json", r#"{"packageManager":"pnpm@10.0.0"}"#)
            .executable("aube");

        let plan = build_sync_plan(&fixture, &selected(Synchronizer::ALL), &fixture);

        assert_eq!(
            plan.commands,
            vec![CommandSpec::new("node", "aube", ["install"])]
        );
        assert!(plan.notices.is_empty());
    }

    #[test]
    fn unpinned_package_json_prefers_aube() {
        let fixture = Fixture::default()
            .file("package.json", "{}")
            .executable("aube")
            .executable("pnpm");

        let plan = build_sync_plan(&fixture, &selected(Synchronizer::ALL), &fixture);

        assert_eq!(
            plan.commands,
            vec![CommandSpec::new("node", "aube", ["install"])]
        );
    }

    #[test]
    fn npm_is_not_used_for_an_unpinned_project_when_explicitly_selected() {
        let fixture = Fixture::default()
            .file("package.json", "{}")
            .executable("npm");

        let plan = build_sync_plan(&fixture, &selected([Synchronizer::Npm]), &fixture);

        assert!(plan.commands.is_empty());
        assert_eq!(
            plan.notices,
            ["skipping node: no selected synchronizer matches this project"]
        );
    }

    #[test]
    fn leaf_selection_limits_language_planning() {
        let fixture = Fixture::default()
            .file("deno.json", "{}")
            .file("package.json", r#"{"packageManager":"bun@1.2.0"}"#)
            .executable("deno")
            .executable("bun");

        let plan = build_sync_plan(&fixture, &selected([Synchronizer::Deno]), &fixture);

        assert_eq!(
            plan.commands,
            vec![CommandSpec::new("deno", "deno", ["install"])]
        );
    }

    #[test]
    fn requirements_file_creates_and_populates_uv_environment() {
        let fixture = Fixture::default()
            .file("requirements.txt", "requests")
            .executable("uv");

        let plan = build_sync_plan(&fixture, &selected([Synchronizer::Uv]), &fixture);

        assert_eq!(
            plan.commands,
            vec![
                CommandSpec::new("python", "uv", ["venv"]),
                CommandSpec::new("python", "uv", ["pip", "install", "-r", "requirements.txt"]),
            ]
        );
    }

    #[test]
    fn tool_only_pyproject_is_not_a_python_project() {
        let fixture = Fixture::default()
            .file("pyproject.toml", "[tool.ruff]\nline-length = 100")
            .executable("uv");

        let plan = build_sync_plan(&fixture, &selected([Synchronizer::Uv]), &fixture);

        assert!(plan.commands.is_empty());
    }
}
