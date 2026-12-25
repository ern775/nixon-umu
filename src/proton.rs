use std::collections::BTreeSet;
use std::fs;

use anyhow::{Result, bail};
use clap_complete::CompletionCandidate;

use crate::config::{Config, paths};

pub const DEFAULT: &str = "GE-Proton";

pub const NONE: &str =
    "no protons downloaded yet, run an exe to get GE-Proton: nixon-umu <path-to-exe>";

const ENV_PREFIXES: &[&str] = &[
    "PROTON_",
    "WINE_",
    "DXVK_",
    "VKD3D_",
    "STEAM_",
    "FEX_",
    "ENABLE_",
    "LOW_LATENCY_",
    "PYROVEIL_",
    "FSR_",
    "MESA_",
];

pub fn list() -> Result<Vec<String>> {
    paths::subdirs(&paths::protons_dir()?)
}

pub fn check_installed(name: &str) -> Result<()> {
    let names = list()?;
    if names.iter().any(|n| n == name) {
        return Ok(());
    }
    if names.is_empty() {
        bail!(NONE);
    }
    bail!("unknown proton {name:?}, see `nixon-umu proton list`");
}

fn version(name: &str) -> Vec<u32> {
    name.split(|c: char| !c.is_ascii_digit())
        .filter_map(|part| part.parse().ok())
        .collect()
}

pub fn installed(name: &str) -> Result<Option<String>> {
    let names = list()?;
    if names.iter().any(|n| n == name) {
        return Ok(Some(name.to_owned()));
    }
    if name != DEFAULT {
        return Ok(None);
    }
    Ok(names
        .into_iter()
        .filter(|n| n.starts_with(DEFAULT))
        .max_by_key(|n| version(n)))
}

pub fn names() -> Vec<CompletionCandidate> {
    list()
        .unwrap_or_default()
        .into_iter()
        .map(CompletionCandidate::new)
        .collect()
}

pub fn set_default(config: &mut Config, name: Option<String>, reset: bool) -> Result<()> {
    let value = match (name, reset) {
        (Some(name), _) => {
            check_installed(&name)?;
            Some(name)
        }
        (None, true) => None,
        (None, false) => {
            println!("{}", config.quick_run_proton());
            return Ok(());
        }
    };
    config.quick_run_proton = value;
    let message = format!("quick-run proton set to {}", config.quick_run_proton());
    config.save_with(message)
}

fn is_env_name(token: &str) -> bool {
    token
        .bytes()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        && ENV_PREFIXES
            .iter()
            .any(|p| token.len() > p.len() && token.starts_with(p))
}

pub fn env_names(name: &str) -> BTreeSet<String> {
    let script = installed(name)
        .ok()
        .flatten()
        .zip(paths::protons_dir().ok())
        .and_then(|(name, dir)| fs::read(dir.join(name).join("proton")).ok())
        .unwrap_or_default();
    String::from_utf8_lossy(&script)
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .filter(|t| is_env_name(t))
        .map(str::to_owned)
        .collect()
}
