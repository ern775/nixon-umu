use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::str::FromStr;

use anyhow::{Error, Result, bail};
use clap_complete::CompletionCandidate;
use clap_complete::engine::{PathCompleter, ValueCompleter};

use crate::completion;
use crate::config::Config;
use crate::env::{EnvMap, PrefixConfig};
use crate::shortcut::Shortcut;
use crate::{prefix, proton};

#[derive(Clone, Debug)]
pub struct Setting {
    pub key: String,
    pub value: String,
}

impl FromStr for Setting {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        match s.split_once('=') {
            Some((key, value)) if !key.is_empty() => Ok(Self {
                key: key.to_owned(),
                value: value.to_owned(),
            }),
            _ => bail!("expected <key>=<value>, got {s:?}"),
        }
    }
}

fn env_candidates(env: Option<&EnvMap>, proton: &str) -> BTreeSet<String> {
    let mut names = proton::env_names(proton);
    names.extend(env.into_iter().flat_map(|env| env.keys().cloned()));
    names
}

fn complete(
    current: &OsStr,
    keys: &[&str],
    env: BTreeSet<String>,
    values: impl Fn(&str) -> Vec<String>,
) -> Vec<CompletionCandidate> {
    let Some(current) = current.to_str() else {
        return Vec::new();
    };
    match current.split_once('=') {
        Some((key, partial)) => values(key)
            .into_iter()
            .filter(|v| v.starts_with(partial))
            .map(|v| CompletionCandidate::new(format!("{key}={v}")))
            .collect(),
        None if current.starts_with("env.") => env
            .into_iter()
            .map(|var| format!("env.{var}="))
            .filter(|c| c.starts_with(current) && !is_set(c))
            .map(CompletionCandidate::new)
            .collect(),
        None => keys
            .iter()
            .filter(|k| k.starts_with(current) && !is_set(k))
            .map(|k| CompletionCandidate::new(*k))
            .collect(),
    }
}

fn is_set(key: &str) -> bool {
    key.ends_with('=') && completion::words().0.iter().any(|w| w.starts_with(key))
}

pub fn typed_name(verb: &str) -> Option<String> {
    let mut args = std::env::args();
    args.find(|arg| arg == verb)?;
    args.next()
}

fn typed_shortcut<'a>(config: &'a Config, verb: &str) -> Option<&'a Shortcut> {
    let name = typed_name(verb)?;
    config
        .shortcuts
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case(&name))
}

fn typed_prefix<'a>(config: &'a Config, verb: &str) -> Option<&'a PrefixConfig> {
    config.prefixes.get(&typed_name(verb)?)
}

pub fn shortcut_settings(current: &OsStr) -> Vec<CompletionCandidate> {
    if let Some(path) = current.to_str().and_then(|c| c.strip_prefix("exe=")) {
        return PathCompleter::file()
            .complete(path.as_ref())
            .into_iter()
            .map(|candidate| candidate.add_prefix("exe="))
            .collect();
    }
    let config = Config::load().unwrap_or_default();
    let shortcut = typed_shortcut(&config, "set");
    let proton = shortcut
        .and_then(|s| prefix::proton(&config, &s.prefix))
        .unwrap_or(proton::DEFAULT);
    complete(
        current,
        &["exe=", "prefix=", "game-id=", "args=", "env."],
        env_candidates(shortcut.map(|s| &s.env), proton),
        |key| match key {
            "prefix" => prefix::all(),
            _ => Vec::new(),
        },
    )
}

fn with_name(current: &OsStr, mut rest: Vec<CompletionCandidate>) -> Vec<CompletionCandidate> {
    let typed = current.to_str().unwrap_or_default();
    if "name=".starts_with(typed) && !is_set("name=") {
        rest.insert(0, CompletionCandidate::new("name="));
    }
    rest
}

pub fn new_shortcut_settings(current: &OsStr) -> Vec<CompletionCandidate> {
    with_name(current, shortcut_settings(current))
}

pub fn new_prefix_settings(current: &OsStr) -> Vec<CompletionCandidate> {
    with_name(current, prefix_settings(current))
}

pub fn prefix_settings(current: &OsStr) -> Vec<CompletionCandidate> {
    let config = Config::load().unwrap_or_default();
    let prefix = typed_prefix(&config, "set");
    let proton = prefix
        .and_then(|p| p.proton.as_deref())
        .unwrap_or(proton::DEFAULT);
    complete(
        current,
        &["proton=", "env."],
        env_candidates(prefix.map(|p| &p.env), proton),
        |key| match key {
            "proton" => proton::list().unwrap_or_default(),
            _ => Vec::new(),
        },
    )
}

pub fn exec_settings(current: &OsStr) -> Vec<CompletionCandidate> {
    complete(
        current,
        &["prefix=", "proton="],
        BTreeSet::new(),
        |key| match key {
            "prefix" => prefix::all(),
            "proton" => proton::list().unwrap_or_default(),
            _ => Vec::new(),
        },
    )
}

fn complete_unset(
    current: &OsStr,
    keys: &[&str],
    env: Option<&EnvMap>,
) -> Vec<CompletionCandidate> {
    let Some(current) = current.to_str() else {
        return Vec::new();
    };
    let candidates: Vec<String> = if current.starts_with("env.") {
        env.into_iter()
            .flat_map(|env| env.keys().map(|var| format!("env.{var}")))
            .collect()
    } else {
        keys.iter()
            .copied()
            .chain(["env."])
            .map(str::to_owned)
            .collect()
    };
    candidates
        .into_iter()
        .filter(|c| c.starts_with(current) && (c == "env." || !completion::words().0.contains(c)))
        .map(CompletionCandidate::new)
        .collect()
}

pub fn shortcut_unset_keys(current: &OsStr) -> Vec<CompletionCandidate> {
    let config = Config::load().unwrap_or_default();
    let env = typed_shortcut(&config, "unset").map(|s| &s.env);
    complete_unset(current, &["args"], env)
}

pub fn prefix_unset_keys(current: &OsStr) -> Vec<CompletionCandidate> {
    let config = Config::load().unwrap_or_default();
    let env = typed_prefix(&config, "unset").map(|p| &p.env);
    complete_unset(current, &["proton"], env)
}
