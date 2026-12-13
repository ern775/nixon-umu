use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap_complete::CompletionCandidate;

use crate::config::{Config, paths};
use crate::env::{self, PrefixConfig};
use crate::options::{self, Selection};
use crate::proton;
use crate::setting::{self, Setting};

fn updated(name: &str) -> String {
    format!("updated prefix {name:?}")
}

pub fn check_name(name: &str) -> Result<()> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') {
        bail!("invalid prefix name {name:?}");
    }
    Ok(())
}

pub fn prefixes_dir(config: &Config) -> Result<&Path> {
    match &config.prefix_dir {
        Some(dir) => Ok(dir),
        None => bail!(
            "prefix directory isn't configured, choose one with `nixon-umu prefix dir <PATH>` \
             or use the default ({}) with `nixon-umu prefix dir --default`",
            paths::default_prefixes_dir()?.display()
        ),
    }
}

pub fn prefix_path(config: &Config, name: &str) -> Result<PathBuf> {
    check_name(name)?;
    Ok(prefixes_dir(config)?.join(name))
}

pub fn set_dir(config: &mut Config, path: Option<PathBuf>) -> Result<()> {
    let Some(path) = path else {
        match &config.prefix_dir {
            Some(dir) => println!("{}", dir.display()),
            None => prefixes_dir(config).map(drop)?,
        }
        return Ok(());
    };
    let dir = std::path::absolute(paths::expand_home(&path)?)?;
    if dir.exists() && !dir.is_dir() {
        bail!("{} isn't a directory", dir.display());
    }
    let moved_from = config
        .prefix_dir
        .as_ref()
        .filter(|old| **old != dir && !paths::subdirs(old).unwrap_or_default().is_empty());
    if let Some(old) = moved_from {
        eprintln!("existing prefixes in {} are not moved", old.display());
    }
    let message = format!("prefix directory set to {}", dir.display());
    config.prefix_dir = Some(dir);
    config.save_with(message)
}

pub fn ensure_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path).with_context(|| format!("couldn't create {}", path.display()))
}

fn ensure_known(config: &Config, name: &str) -> Result<PathBuf> {
    let path = prefix_path(config, name)?;
    if !path.exists() && !config.prefixes.contains_key(name) {
        bail!("unknown prefix {name:?}");
    }
    Ok(path)
}

pub fn proton<'a>(config: &'a Config, name: &str) -> Option<&'a str> {
    config.prefixes.get(name)?.proton.as_deref()
}

fn assign(prefix: &mut PrefixConfig, Setting { key, value }: Setting) -> Result<()> {
    if key == "proton" {
        if !proton::list()?.contains(&value) {
            bail!("unknown proton {value:?}");
        }
        prefix.proton = Some(value);
    } else if let Some(var) = key.strip_prefix("env.") {
        env::check(var, &value)?;
        prefix.env.insert(var.to_owned(), value);
    } else {
        bail!("unknown key {key:?} (proton, env.KEY)");
    }
    Ok(())
}

pub fn add(config: &mut Config, name: &str, settings: Vec<Setting>) -> Result<()> {
    let path = prefix_path(config, name)?;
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
    config.save_with(updated(name))
}

pub fn unset(config: &mut Config, name: &str, keys: Vec<String>) -> Result<()> {
    ensure_known(config, name)?;
    let prefix = config.prefixes.entry(name.to_owned()).or_default();
    for key in keys {
        if key == "proton" {
            prefix.proton = None;
        } else if let Some(var) = key.strip_prefix("env.") {
            env::unset(&mut prefix.env, var);
        } else {
            bail!("can't unset {key:?} (proton, env.KEY)");
        }
    }
    config.prefixes.retain(|_, p| !p.is_empty());
    config.save_with(updated(name))
}

pub fn use_options(config: &mut Config, name: &str, selections: Vec<Selection>) -> Result<()> {
    ensure_known(config, name)?;
    let prefix = config.prefixes.entry(name.to_owned()).or_default();
    options::select(&mut prefix.options, selections)?;
    config.save_with(updated(name))
}

pub fn drop_options(config: &mut Config, name: &str, names: Vec<String>) -> Result<()> {
    ensure_known(config, name)?;
    let prefix = config.prefixes.entry(name.to_owned()).or_default();
    options::deselect(&mut prefix.options, names);
    config.prefixes.retain(|_, p| !p.is_empty());
    config.save_with(updated(name))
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

pub fn list(config: &Config) -> Result<Vec<String>> {
    paths::subdirs(prefixes_dir(config)?)
}

pub fn all() -> Vec<String> {
    let config = Config::load().unwrap_or_default();
    let mut names = list(&config).unwrap_or_default();
    names.extend(config.prefixes.into_keys());
    names.sort();
    names.dedup();
    names
}

pub fn names() -> Vec<CompletionCandidate> {
    all().into_iter().map(CompletionCandidate::new).collect()
}
