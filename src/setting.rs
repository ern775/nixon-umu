use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::str::FromStr;

use anyhow::{Error, Result, bail};
use clap_complete::CompletionCandidate;

use crate::config::Config;
use crate::env::EnvMap;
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
            _ => bail!("expected KEY=VALUE, got {s:?}"),
        }
    }
}

fn env_candidates(env: Option<&EnvMap>, proton: &str) -> BTreeSet<String> {
    let mut names = proton::env_names(proton);
    names.extend(env.into_iter().flatten().map(|(var, _)| var.clone()));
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
            .filter(|c| c.starts_with(current))
            .map(CompletionCandidate::new)
            .collect(),
        None => keys
            .iter()
            .filter(|k| k.starts_with(current))
            .map(|k| CompletionCandidate::new(*k))
            .collect(),
    }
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

fn typed_prefix_env<'a>(config: &'a Config, verb: &str) -> Option<&'a EnvMap> {
    let name = typed_name(verb)?;
    Some(&config.prefixes.get(&name)?.env)
}

pub fn shortcut_settings(current: &OsStr) -> Vec<CompletionCandidate> {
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

pub fn prefix_settings(current: &OsStr) -> Vec<CompletionCandidate> {
    let config = Config::load().unwrap_or_default();
    let name = typed_name("set");
    let proton = name
        .as_deref()
        .and_then(|n| prefix::proton(&config, n))
        .unwrap_or(proton::DEFAULT);
    let env = typed_prefix_env(&config, "set");
    complete(
        current,
        &["proton=", "env."],
        env_candidates(env, proton),
        |key| match key {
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
    let candidates: Vec<String> = match current.strip_prefix("env.") {
        Some(_) => env
            .into_iter()
            .flatten()
            .map(|(var, _)| format!("env.{var}"))
            .collect(),
        None => keys
            .iter()
            .copied()
            .chain(["env."])
            .map(str::to_owned)
            .collect(),
    };
    candidates
        .into_iter()
        .filter(|c| c.starts_with(current))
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
    let env = typed_prefix_env(&config, "unset");
    complete_unset(current, &["proton"], env)
}
