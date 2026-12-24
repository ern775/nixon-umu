use std::collections::BTreeMap;

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::options::{self, OptionMap};
use crate::shortcut::Shortcut;

pub type EnvMap = BTreeMap<String, String>;
pub type Resolved = BTreeMap<String, (String, Origin)>;

#[derive(Default, Serialize, Deserialize)]
pub struct PrefixConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proton: Option<String>,
    #[serde(default, skip_serializing_if = "EnvMap::is_empty")]
    pub env: EnvMap,
    #[serde(
        default,
        with = "options::flags",
        skip_serializing_if = "OptionMap::is_empty"
    )]
    pub options: OptionMap,
}

impl PrefixConfig {
    pub fn is_empty(&self) -> bool {
        self.env.is_empty() && self.options.is_empty() && self.proton.is_none()
    }
}

#[derive(Clone, Copy)]
pub enum Origin {
    Prefix,
    Shortcut,
}

pub fn check(key: &str, value: &str) -> Result<()> {
    let mut chars = key.chars();
    let valid = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !valid {
        bail!(
            "invalid variable name {key:?} (use letters, digits and _, not starting with a digit)"
        );
    }
    if value.contains('\0') {
        bail!("value of {key} contains a NUL byte");
    }
    Ok(())
}

pub fn unset(env: &mut EnvMap, var: &str) {
    if env.remove(var).is_none() {
        eprintln!("{var} was not set");
    }
}

fn tag(
    map: &BTreeMap<String, String>,
    origin: Origin,
) -> impl Iterator<Item = (String, (String, Origin))> + '_ {
    map.iter()
        .map(move |(k, v)| (k.clone(), (v.clone(), origin)))
}

pub fn resolve_options(config: &Config, shortcut: &Shortcut) -> Resolved {
    let prefix = config.prefixes.get(&shortcut.prefix);
    prefix
        .into_iter()
        .flat_map(|p| tag(&p.options, Origin::Prefix))
        .chain(tag(&shortcut.options, Origin::Shortcut))
        .collect()
}

pub fn resolve_env(config: &Config, shortcut: &Shortcut) -> Resolved {
    let prefix = config.prefixes.get(&shortcut.prefix);
    let from_options =
        resolve_options(config, shortcut)
            .into_iter()
            .flat_map(|(name, (value, origin))| {
                options::env_vars(&name, &value)
                    .into_iter()
                    .map(move |(var, value)| (var, (value, origin)))
            });
    from_options
        .chain(prefix.into_iter().flat_map(|p| tag(&p.env, Origin::Prefix)))
        .chain(tag(&shortcut.env, Origin::Shortcut))
        .collect()
}

pub fn resolve(config: &Config, shortcut: &Shortcut) -> EnvMap {
    resolve_env(config, shortcut)
        .into_iter()
        .map(|(var, (value, _))| (var, value))
        .collect()
}
