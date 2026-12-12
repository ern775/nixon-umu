pub mod paths;

use std::collections::BTreeMap;
use std::fs;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::env::PrefixConfig;
use crate::shortcut::Shortcut;

#[derive(Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default, rename = "shortcut")]
    pub shortcuts: Vec<Shortcut>,
    #[serde(default, rename = "prefix", skip_serializing_if = "BTreeMap::is_empty")]
    pub prefixes: BTreeMap<String, PrefixConfig>,
}

impl Config {
    pub fn load() -> Result<Self> {
        let path = paths::config_file()?;
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = fs::read_to_string(&path)?;
        toml::from_str(&text).with_context(|| format!("couldn't parse {}", path.display()))
    }

    pub fn save(&self) -> Result<()> {
        fs::create_dir_all(paths::config_dir()?)?;
        fs::write(paths::config_file()?, toml::to_string_pretty(self)?)?;
        Ok(())
    }
}
