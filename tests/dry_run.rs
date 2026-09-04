#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

struct Fixture {
    root: PathBuf,
    bin: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("depop-dry-run-{nonce}"));
        let bin = root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        Self { root, bin }
    }

    fn file(&self, path: &str, contents: &str) {
        fs::write(self.root.join(path), contents).unwrap();
    }

    fn executable(&self, name: &str) {
        let path = self.bin.join(name);
        fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(path, permissions).unwrap();
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

#[test]
fn dry_run_prints_the_selected_polyglot_plan() {
    let fixture = Fixture::new();
    fixture.file("pyproject.toml", "[project]\nname = 'fixture'\n");
    fixture.file("package.json", r#"{"packageManager":"pnpm@10.0.0"}"#);
    fixture.file("Cargo.toml", "[package]\nname = 'fixture'\n");
    fixture.executable("uv");
    fixture.executable("aube");
    fixture.executable("pnpm");
    fixture.executable("cargo");

    let output = Command::new(env!("CARGO_BIN_EXE_depop"))
        .args(["--dry-run", "--python", "--typescript", "--cargo"])
        .arg(&fixture.root)
        .env("PATH", &fixture.bin)
        .output()
        .unwrap();

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "python: uv sync\nnode: pnpm install\nrust: cargo fetch\n"
    );
    assert_eq!(String::from_utf8(output.stderr).unwrap(), "");
}

#[test]
fn completions_cover_selection_flags_for_every_requested_shell() {
    for shell in ["bash", "zsh", "fish"] {
        let output = Command::new(env!("CARGO_BIN_EXE_depop"))
            .args(["completions", shell])
            .output()
            .unwrap();

        assert!(output.status.success(), "{shell} completions failed");
        let script = String::from_utf8(output.stdout).unwrap();
        for flag in ["dry-run", "typescript", "no-aube", "no-go"] {
            assert!(script.contains(flag), "{shell} completions omit {flag}");
        }
    }
}
