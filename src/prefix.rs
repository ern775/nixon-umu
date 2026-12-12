use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap_complete::CompletionCandidate;

use crate::config::{Config, paths};
use crate::env::{self, EnvVar, PrefixConfig};
use crate::options::{self, Selection};
use crate::proton;
use crate::setting::{self, Setting};

pub fn prefix_path(name: &str) -> Result<PathBuf> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') {
        bail!("invalid prefix name {name:?}");
    }
    Ok(paths::prefixes_dir()?.join(name))
}

pub fn ensure_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path).with_context(|| format!("couldn't create {}", path.display()))
}

fn ensure_known(config: &Config, name: &str) -> Result<PathBuf> {
    let path = prefix_path(name)?;
    if !path.exists() && !config.prefixes.contains_key(name) {
        bail!("unknown prefix {name:?}");
    }
    Ok(path)
}

pub fn proton<'a>(config: &'a Config, name: &str) -> Option<&'a str> {
    config.prefixes.get(name)?.proton.as_deref()
}

fn assign(prefix: &mut PrefixConfig, setting: Setting) -> Result<()> {
    let Setting { key, value } = setting;
    match key.as_str() {
        "proton" => {
            if !proton::list()?.contains(&value) {
                bail!("unknown proton {value:?}");
            }
            prefix.proton = Some(value);
        }
        _ => match key.strip_prefix("env.") {
            Some(var) => {
                let var = EnvVar::new(var, value)?;
                prefix.env.insert(var.key, var.value);
            }
            None => bail!("unknown key {key:?} (proton, env.KEY)"),
        },
    }
    Ok(())
}

pub fn add(config: &mut Config, name: &str, settings: Vec<Setting>) -> Result<()> {
    let path = prefix_path(name)?;
    if path.exists() {
        bail!("prefix {name:?} already exists");
    }
    let mut prefix = PrefixConfig::default();
    for setting in settings {
        assign(&mut prefix, setting)?;
    }
    ensure_dir(&path)?;
    println!("created {}", path.display());
    if !prefix.is_empty() {
        config.prefixes.insert(name.to_owned(), prefix);
        config.save()?;
    }
    Ok(())
}

pub fn set(config: &mut Config, name: &str, settings: Vec<Setting>) -> Result<()> {
    ensure_known(config, name)?;
    let prefix = config.prefixes.entry(name.to_owned()).or_default();
    for setting in settings {
        assign(prefix, setting)?;
    }
    config.save()
}

pub fn unset(config: &mut Config, name: &str, keys: Vec<String>) -> Result<()> {
    ensure_known(config, name)?;
    let prefix = config.prefixes.entry(name.to_owned()).or_default();
    for key in keys {
        match key.as_str() {
            "proton" => prefix.proton = None,
            _ => match key.strip_prefix("env.") {
                Some(var) => env::unset(&mut prefix.env, var),
                None => bail!("can't unset {key:?} (proton, env.KEY)"),
            },
        }
    }
    config.prefixes.retain(|_, p| !p.is_empty());
    config.save()
}

pub fn use_options(config: &mut Config, name: &str, selections: Vec<Selection>) -> Result<()> {
    ensure_known(config, name)?;
    let prefix = config.prefixes.entry(name.to_owned()).or_default();
    options::select(&mut prefix.options, selections)?;
    config.save()
}

pub fn drop_options(config: &mut Config, name: &str, names: Vec<String>) -> Result<()> {
    ensure_known(config, name)?;
    let prefix = config.prefixes.entry(name.to_owned()).or_default();
    options::deselect(&mut prefix.options, names);
    config.prefixes.retain(|_, p| !p.is_empty());
    config.save()
}

pub fn option_names() -> Vec<CompletionCandidate> {
    let config = Config::load().unwrap_or_default();
    let prefix = setting::typed_name("drop").and_then(|name| config.prefixes.get(&name));
    options::deselectable(prefix.map(|p| &p.options))
}

pub fn show(config: &Config, name: &str) -> Result<()> {
    let path = ensure_known(config, name)?;
    println!("path={}", path.display());
    if let Some(prefix) = config.prefixes.get(name) {
        if let Some(proton) = &prefix.proton {
            println!("proton={proton}");
        }
        for (name, value) in &prefix.options {
            println!("{name}={value}");
        }
        for (k, v) in &prefix.env {
            println!("env.{k}={v}");
        }
    }
    Ok(())
}

pub fn list() -> Result<Vec<String>> {
    let dir = paths::prefixes_dir()?;
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    Ok(names)
}

pub fn all() -> Vec<String> {
    let mut names = list().unwrap_or_default();
    if let Ok(config) = Config::load() {
        names.extend(config.prefixes.into_keys());
    }
    names.sort();
    names.dedup();
    names
}

pub fn names() -> Vec<CompletionCandidate> {
    all().into_iter().map(CompletionCandidate::new).collect()
}
