use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::options::{self, OptionMap};

pub type EnvMap = BTreeMap<String, String>;

#[derive(Default, Serialize, Deserialize)]
pub struct PrefixConfig {
    #[serde(default, skip_serializing_if = "EnvMap::is_empty")]
    pub env: EnvMap,
    #[serde(default, skip_serializing_if = "OptionMap::is_empty")]
    pub options: OptionMap,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proton: Option<String>,
}

impl PrefixConfig {
    pub fn is_empty(&self) -> bool {
        self.env.is_empty() && self.options.is_empty() && self.proton.is_none()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvVar {
    pub key: String,
    pub value: String,
}

impl EnvVar {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Result<Self> {
        let (key, value) = (key.into(), value.into());
        validate_key(&key)?;
        if value.contains('\0') {
            bail!("value of {key} contains a NUL byte");
        }
        Ok(Self { key, value })
    }
}

impl FromStr for EnvVar {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        let Some((key, value)) = s.split_once('=') else {
            bail!("expected KEY=VALUE, got {s:?}");
        };
        Self::new(key, value)
    }
}

impl fmt::Display for EnvVar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}={}", self.key, self.value)
    }
}

pub fn validate_key(key: &str) -> Result<()> {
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
    Ok(())
}

pub fn unset(env: &mut EnvMap, var: &str) {
    if env.remove(var).is_none() {
        eprintln!("note: {var} was not set");
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Prefix,
    Shortcut,
}

pub fn resolve(config: &Config, shortcut: &crate::shortcut::Shortcut) -> EnvMap {
    resolve_with_origin(config, shortcut)
        .into_iter()
        .map(|(k, (v, _))| (k, v))
        .collect()
}

pub fn resolve_options(
    config: &Config,
    shortcut: &crate::shortcut::Shortcut,
) -> BTreeMap<String, (String, Origin)> {
    let mut out = BTreeMap::new();
    if let Some(p) = config.prefixes.get(&shortcut.prefix) {
        for (k, v) in &p.options {
            out.insert(k.clone(), (v.clone(), Origin::Prefix));
        }
    }
    for (k, v) in &shortcut.options {
        out.insert(k.clone(), (v.clone(), Origin::Shortcut));
    }
    out
}

pub fn resolve_with_origin(
    config: &Config,
    shortcut: &crate::shortcut::Shortcut,
) -> BTreeMap<String, (String, Origin)> {
    let mut out = BTreeMap::new();
    for (name, (value, origin)) in resolve_options(config, shortcut) {
        for (var, value) in options::env_vars(&name, &value) {
            out.insert(var, (value, origin));
        }
    }
    if let Some(p) = config.prefixes.get(&shortcut.prefix) {
        for (k, v) in &p.env {
            out.insert(k.clone(), (v.clone(), Origin::Prefix));
        }
    }
    for (k, v) in &shortcut.env {
        out.insert(k.clone(), (v.clone(), Origin::Shortcut));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shortcut::Shortcut;

    fn shortcut(prefix: &str, env: &[(&str, &str)]) -> Shortcut {
        Shortcut {
            name: "game".into(),
            exe: "/g.exe".into(),
            prefix: prefix.into(),
            game_id: "umu-0".into(),
            args: vec![],
            options: OptionMap::new(),
            env: env
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }
    }

    #[test]
    fn parses_key_value() {
        let v: EnvVar = "WINEDLLOVERRIDES=dxgi=n,b".parse().unwrap();
        assert_eq!(v.key, "WINEDLLOVERRIDES");
        assert_eq!(v.value, "dxgi=n,b");
        assert_eq!("EMPTY=".parse::<EnvVar>().unwrap().value, "");
    }

    #[test]
    fn rejects_bad_input() {
        assert!("NOEQUALS".parse::<EnvVar>().is_err());
        assert!("=x".parse::<EnvVar>().is_err());
        assert!("1BAD=x".parse::<EnvVar>().is_err());
        assert!("BAD-NAME=x".parse::<EnvVar>().is_err());
        assert!("A B=x".parse::<EnvVar>().is_err());
    }

    #[test]
    fn shortcut_overrides_prefix() {
        let mut config = Config::default();
        config.prefixes.insert(
            "p".into(),
            PrefixConfig {
                env: [("A", "prefix"), ("B", "prefix")]
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
                ..Default::default()
            },
        );
        let s = shortcut("p", &[("B", "shortcut"), ("C", "shortcut")]);
        let env = resolve(&config, &s);
        assert_eq!(env["A"], "prefix");
        assert_eq!(env["B"], "shortcut");
        assert_eq!(env["C"], "shortcut");
    }

    #[test]
    fn other_prefix_is_not_inherited() {
        let mut config = Config::default();
        config.prefixes.insert(
            "other".into(),
            PrefixConfig {
                env: [("A".to_string(), "x".to_string())].into_iter().collect(),
                ..Default::default()
            },
        );
        assert!(resolve(&config, &shortcut("p", &[])).is_empty());
    }

    #[test]
    fn shortcut_option_overrides_prefix() {
        let mut config = Config::default();
        config.prefixes.insert(
            "p".into(),
            PrefixConfig {
                options: [("mangohud", "on"), ("winedebug", "-all")]
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
                ..Default::default()
            },
        );
        let mut s = shortcut("p", &[]);
        s.options.insert("mangohud".into(), "off".into());
        let env = resolve(&config, &s);
        assert!(!env.contains_key("MANGOHUD"));
        assert_eq!(env["WINEDEBUG"], "-all");
    }

    #[test]
    fn env_wins_over_option() {
        let config = Config::default();
        let mut s = shortcut("p", &[("MANGOHUD", "0")]);
        s.options.insert("mangohud".into(), "on".into());
        assert_eq!(resolve(&config, &s)["MANGOHUD"], "0");
    }
}
