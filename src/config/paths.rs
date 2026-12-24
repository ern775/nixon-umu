use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow};
use directories::{BaseDirs, ProjectDirs};

pub fn config_dir() -> Result<PathBuf> {
    let dirs =
        ProjectDirs::from("", "", "nixon-umu").ok_or_else(|| anyhow!("no home directory"))?;
    Ok(dirs.config_dir().to_path_buf())
}

pub fn config_file() -> Result<PathBuf> {
    Ok(config_dir()?.join("config.nix"))
}

pub fn legacy_config_file() -> Result<PathBuf> {
    Ok(config_dir()?.join("config.toml"))
}

fn base_dirs() -> Result<BaseDirs> {
    BaseDirs::new().ok_or_else(|| anyhow!("no home directory"))
}

pub fn default_prefixes_dir() -> Result<PathBuf> {
    Ok(base_dirs()?.home_dir().join("Games/umu"))
}

pub fn expand_home(path: &Path) -> Result<PathBuf> {
    Ok(match path.strip_prefix("~") {
        Ok(rest) => base_dirs()?.home_dir().join(rest),
        Err(_) => path.to_path_buf(),
    })
}

pub fn protons_dir() -> Result<PathBuf> {
    Ok(base_dirs()?.data_dir().join("Steam/compatibilitytools.d"))
}

pub fn subdirs(dir: &Path) -> Result<Vec<String>> {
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
