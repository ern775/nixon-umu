pub mod paths;

use std::collections::BTreeMap;
use std::fs;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::env::PrefixConfig;
use crate::options;
use crate::prefix;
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
        let mut config: Self =
            toml::from_str(&text).with_context(|| format!("couldn't parse {}", path.display()))?;
        config.sort();
        Ok(config)
    }

    pub fn sort(&mut self) {
        self.shortcuts
            .sort_by_cached_key(|s| (s.name.to_lowercase(), s.name.clone()));
    }

    pub fn validate(&self) -> Result<()> {
        for (i, s) in self.shortcuts.iter().enumerate() {
            if self.shortcuts[..i]
                .iter()
                .any(|o| o.name.eq_ignore_ascii_case(&s.name))
            {
                bail!("duplicate shortcut {:?}", s.name);
            }
            prefix::prefix_path(&s.prefix)?;
            options::validate(&s.options)?;
        }
        for (name, p) in &self.prefixes {
            prefix::prefix_path(name)?;
            options::validate(&p.options)?;
        }
        Ok(())
    }

    pub fn save(&mut self) -> Result<()> {
        self.sort();
        fs::create_dir_all(paths::config_dir()?)?;
        fs::write(paths::config_file()?, toml::to_string_pretty(self)?)?;
        Ok(())
    }
}
