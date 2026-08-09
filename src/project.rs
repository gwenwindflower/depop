use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

pub trait ProjectFiles {
    fn exists(&self, path: &str) -> bool;
    fn read(&self, path: &str) -> io::Result<String>;
}

pub struct Project {
    root: PathBuf,
}

impl Project {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}

pub fn resolve_project_root(directory: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(directory) = directory {
        if !directory.is_dir() {
            return Err(format!("not a directory: {}", directory.display()));
        }
        return directory
            .canonicalize()
            .map_err(|error| format!("could not resolve {}: {error}", directory.display()));
    }

    if let Ok(output) = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
        && output.status.success()
    {
        let root = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if !root.is_empty() {
            return Ok(PathBuf::from(root));
        }
    }

    std::env::current_dir()
        .map_err(|error| format!("could not determine current directory: {error}"))
}

impl ProjectFiles for Project {
    fn exists(&self, path: &str) -> bool {
        self.root.join(path).is_file()
    }

    fn read(&self, path: &str) -> io::Result<String> {
        fs::read_to_string(self.root.join(path))
    }
}
