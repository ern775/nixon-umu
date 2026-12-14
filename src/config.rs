pub mod paths;

use std::collections::BTreeMap;
use std::fmt::Display;
use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::env::PrefixConfig;
use crate::options;
use crate::prefix;
use crate::proton;
use crate::shortcut::Shortcut;

#[derive(Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix_dir: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_prefix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_proton: Option<String>,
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
        let text = fs::read_to_string(&path)
            .with_context(|| format!("couldn't read {}", path.display()))?;
        let mut config: Self =
            toml::from_str(&text).with_context(|| format!("couldn't parse {}", path.display()))?;
        config.sort();
        Ok(config)
    }

    pub fn default_prefix(&self) -> &str {
        self.default_prefix.as_deref().unwrap_or(prefix::DEFAULT)
    }

    pub fn default_proton(&self) -> &str {
        self.default_proton.as_deref().unwrap_or(proton::DEFAULT)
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
            prefix::check_name(&s.prefix)?;
            options::validate(&s.options)?;
        }
        for (name, p) in &self.prefixes {
            prefix::check_name(name)?;
            options::validate(&p.options)?;
        }
        Ok(())
    }

    pub fn save(&mut self) -> Result<()> {
        self.sort();
        let dir = paths::config_dir()?;
        fs::create_dir_all(&dir).with_context(|| format!("couldn't create {}", dir.display()))?;
        let path = paths::config_file()?;
        fs::write(&path, toml::to_string_pretty(self)?)
            .with_context(|| format!("couldn't save {}", path.display()))
    }

    pub fn save_with(&mut self, message: impl Display) -> Result<()> {
        self.save()?;
        println!("{message}");
        Ok(())
    }
}
