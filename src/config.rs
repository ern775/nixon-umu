mod nix;
pub mod paths;
mod shortcuts;

use std::collections::BTreeMap;
use std::fmt::Display;
use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::env::PrefixConfig;
use crate::options;
use crate::prefix;
use crate::proton;
use crate::shortcut::Shortcut;

#[derive(Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix_dir: Option<PathBuf>,
    #[serde(
        default,
        alias = "default_prefix",
        skip_serializing_if = "Option::is_none"
    )]
    pub quick_run_prefix: Option<String>,
    #[serde(
        default,
        alias = "default_proton",
        skip_serializing_if = "Option::is_none"
    )]
    pub quick_run_proton: Option<String>,
    #[serde(default, with = "shortcuts", skip_serializing_if = "Vec::is_empty")]
    pub shortcuts: Vec<Shortcut>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub prefixes: BTreeMap<String, PrefixConfig>,
}

impl Config {
    pub fn load() -> Result<Self> {
        let path = paths::config_file()?;
        if !path.exists() {
            return Self::migrate();
        }
        let text = fs::read_to_string(&path)
            .with_context(|| format!("couldn't read {}", path.display()))?;
        Self::parse(&text).with_context(|| format!("couldn't parse {}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Self> {
        if text.trim().is_empty() {
            return Ok(Self::default());
        }
        Self::from_value(nix::parse(text)?)
    }

    fn from_value(value: Value) -> Result<Self> {
        let mut config: Self = serde_json::from_value(value)?;
        config.sort();
        Ok(config)
    }

    fn migrate() -> Result<Self> {
        let old = paths::legacy_config_file()?;
        if !old.exists() {
            return Ok(Self::default());
        }
        let text =
            fs::read_to_string(&old).with_context(|| format!("couldn't read {}", old.display()))?;
        let mut config = Self::from_toml(&text)
            .with_context(|| format!("couldn't convert {}", old.display()))?;
        config.save()?;
        eprintln!(
            "converted {} to {}",
            old.display(),
            paths::config_file()?.display()
        );
        Ok(config)
    }

    fn from_toml(text: &str) -> Result<Self> {
        let mut table: toml::Table = toml::from_str(text)?;
        if let Some(toml::Value::Array(old)) = table.remove("shortcut") {
            let mut shortcuts = toml::Table::new();
            for mut shortcut in old {
                let name = match shortcut.as_table_mut().and_then(|s| s.remove("name")) {
                    Some(toml::Value::String(name)) => name,
                    _ => bail!("shortcut without a name"),
                };
                if shortcuts.insert(name.clone(), shortcut).is_some() {
                    bail!("duplicate shortcut {name:?}");
                }
            }
            table.insert("shortcuts".to_owned(), shortcuts.into());
        }
        if let Some(prefixes) = table.remove("prefix") {
            table.insert("prefixes".to_owned(), prefixes);
        }
        Self::from_value(serde_json::to_value(table)?)
    }

    pub fn quick_run_prefix(&self) -> &str {
        self.quick_run_prefix.as_deref().unwrap_or(prefix::DEFAULT)
    }

    pub fn quick_run_proton(&self) -> &str {
        self.quick_run_proton.as_deref().unwrap_or(proton::DEFAULT)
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
        let value = serde_json::to_value(&*self)?;
        let text = if path.exists() {
            nix::update(&fs::read_to_string(&path)?, &value)
                .with_context(|| format!("couldn't update {}", path.display()))?
        } else {
            nix::render(&value)
        };
        fs::write(&path, text).with_context(|| format!("couldn't save {}", path.display()))
    }

    pub fn save_with(&mut self, message: impl Display) -> Result<()> {
        self.save()?;
        println!("{message}");
        Ok(())
    }
}
