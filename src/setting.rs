use std::ffi::OsStr;
use std::str::FromStr;

use anyhow::{Error, Result, bail};
use clap_complete::CompletionCandidate;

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

fn complete(
    current: &OsStr,
    keys: &[&str],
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
        None => keys
            .iter()
            .filter(|k| k.starts_with(current))
            .map(|k| CompletionCandidate::new(*k))
            .collect(),
    }
}

pub fn shortcut_settings(current: &OsStr) -> Vec<CompletionCandidate> {
    complete(
        current,
        &["exe=", "prefix=", "game-id=", "args=", "env."],
        |key| match key {
            "prefix" => prefix::all(),
            _ => Vec::new(),
        },
    )
}

pub fn prefix_settings(current: &OsStr) -> Vec<CompletionCandidate> {
    complete(current, &["proton=", "env."], |key| match key {
        "proton" => proton::list().unwrap_or_default(),
        _ => Vec::new(),
    })
}

pub fn shortcut_unset_keys() -> Vec<CompletionCandidate> {
    vec![CompletionCandidate::new("args")]
}

pub fn prefix_unset_keys() -> Vec<CompletionCandidate> {
    vec![CompletionCandidate::new("proton")]
}
