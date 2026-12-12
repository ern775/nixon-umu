use std::path::PathBuf;

use anyhow::{Result, anyhow};
use directories::{BaseDirs, ProjectDirs};

pub fn config_dir() -> Result<PathBuf> {
    let dirs =
        ProjectDirs::from("", "", "nixon-umu").ok_or_else(|| anyhow!("no home directory"))?;
    Ok(dirs.config_dir().to_path_buf())
}

pub fn config_file() -> Result<PathBuf> {
    Ok(config_dir()?.join("config.toml"))
}

pub fn prefixes_dir() -> Result<PathBuf> {
    let dirs = BaseDirs::new().ok_or_else(|| anyhow!("no home directory"))?;
    Ok(dirs.home_dir().join("Games/umu"))
}

pub fn protons_dir() -> Result<PathBuf> {
    let dirs = BaseDirs::new().ok_or_else(|| anyhow!("no home directory"))?;
    Ok(dirs.data_dir().join("Steam/compatibilitytools.d"))
}
