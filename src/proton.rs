use std::fs;

use anyhow::Result;
use clap_complete::CompletionCandidate;

use crate::config::paths;

pub fn list() -> Result<Vec<String>> {
    let dir = paths::protons_dir()?;
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.path().is_dir() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    Ok(names)
}

pub fn names() -> Vec<CompletionCandidate> {
    list()
        .unwrap_or_default()
        .into_iter()
        .map(CompletionCandidate::new)
        .collect()
}
