use std::path::{Path, PathBuf};

use crate::env::{self, EnvMap};

use anyhow::{Context, Result, bail};
use clap_complete::CompletionCandidate;
use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::{prefix, runner};

#[derive(Serialize, Deserialize)]
pub struct Shortcut {
    pub name: String,
    pub exe: PathBuf,
    pub prefix: String,
    pub game_id: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "EnvMap::is_empty")]
    pub env: EnvMap,
}

fn find<'a>(config: &'a Config, name: &str) -> Option<&'a Shortcut> {
    config
        .shortcuts
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case(name))
}

fn find_mut<'a>(config: &'a mut Config, name: &str) -> Result<&'a mut Shortcut> {
    config
        .shortcuts
        .iter_mut()
        .find(|s| s.name.eq_ignore_ascii_case(name))
        .with_context(|| format!("unknown shortcut {name:?}"))
}

fn canonical(exe: &Path) -> Result<PathBuf> {
    exe.canonicalize()
        .with_context(|| format!("couldn't find {}", exe.display()))
}

pub fn names() -> Vec<CompletionCandidate> {
    let Ok(config) = Config::load() else {
        return Vec::new();
    };
    let bash = std::env::var_os("_CLAP_COMPLETE_COMP_TYPE").is_some();
    config
        .shortcuts
        .into_iter()
        .map(|s| CompletionCandidate::new(if bash { bash_escape(&s.name) } else { s.name }))
        .collect()
}

fn bash_escape(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if !(c.is_alphanumeric() || "-_./".contains(c)) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

pub fn run(config: &Config, name: &str, extra_args: &[String], dry_run: bool) -> Result<()> {
    let Some(shortcut) = find(config, name) else {
        bail!("unknown shortcut {name:?}");
    };
    let proton = config
        .prefixes
        .get(&shortcut.prefix)
        .and_then(|p| p.proton.as_deref())
        .unwrap_or("GE-Proton");
    runner::run(
        shortcut,
        proton,
        &env::resolve(config, shortcut),
        extra_args,
        dry_run,
    )
}

pub fn list(config: &Config) {
    for s in &config.shortcuts {
        println!("{}\t{}\t{}", s.name, s.prefix, s.exe.display());
    }
}

pub fn add(config: &mut Config, mut shortcut: Shortcut) -> Result<()> {
    if find(config, &shortcut.name).is_some() {
        bail!("shortcut {:?} already exists", shortcut.name);
    }
    prefix::prefix_path(&shortcut.prefix)?;
    shortcut.exe = canonical(&shortcut.exe)?;
    config.shortcuts.push(shortcut);
    config.save()
}

pub fn remove(config: &mut Config, name: &str) -> Result<()> {
    let Some(i) = config
        .shortcuts
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(name))
    else {
        bail!("unknown shortcut {name:?}");
    };
    config.shortcuts.remove(i);
    config.save()
}

pub fn rename(config: &mut Config, name: &str, new_name: &str) -> Result<()> {
    let taken = config
        .shortcuts
        .iter()
        .any(|s| s.name.eq_ignore_ascii_case(new_name) && !s.name.eq_ignore_ascii_case(name));
    if taken {
        bail!("shortcut {new_name:?} already exists");
    }
    find_mut(config, name)?.name = new_name.to_owned();
    config.save()
}

pub fn set_exe(config: &mut Config, name: &str, exe: &Path) -> Result<()> {
    let exe = canonical(exe)?;
    find_mut(config, name)?.exe = exe;
    config.save()
}

pub fn set_prefix(config: &mut Config, name: &str, prefix: &str) -> Result<()> {
    prefix::prefix_path(prefix)?;
    find_mut(config, name)?.prefix = prefix.to_owned();
    config.save()
}

pub fn set_game_id(config: &mut Config, name: &str, game_id: &str) -> Result<()> {
    find_mut(config, name)?.game_id = game_id.to_owned();
    config.save()
}

pub fn set_args(config: &mut Config, name: &str, args: Vec<String>) -> Result<()> {
    find_mut(config, name)?.args = args;
    config.save()
}
