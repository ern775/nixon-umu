use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap_complete::CompletionCandidate;

use crate::config::{Config, paths};

pub fn prefix_path(name: &str) -> Result<PathBuf> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') {
        bail!("invalid prefix name {name:?}");
    }
    Ok(paths::prefixes_dir()?.join(name))
}

pub fn ensure_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path).with_context(|| format!("couldn't create {}", path.display()))
}

pub fn create(name: &str) -> Result<()> {
    let path = prefix_path(name)?;
    if path.exists() {
        bail!("prefix {name:?} already exists");
    }
    ensure_dir(&path)?;
    println!("created {}", path.display());
    Ok(())
}

pub fn list() -> Result<Vec<String>> {
    let dir = paths::prefixes_dir()?;
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    Ok(names)
}

pub fn names() -> Vec<CompletionCandidate> {
    let mut names = list().unwrap_or_default();
    if let Ok(config) = Config::load() {
        names.extend(config.prefixes.into_keys());
    }
    names.sort();
    names.dedup();
    names.into_iter().map(CompletionCandidate::new).collect()
}
