use std::{fs, path::PathBuf};

use crate::config::paths;

use anyhow::Result;

pub struct Proton {
    name: String,
    path: PathBuf,
}

pub fn list() -> Result<Vec<String>> {
    let dir = paths::protons_dir()?;
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() || entry.file_type()?.is_symlink() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    Ok(names)
}
