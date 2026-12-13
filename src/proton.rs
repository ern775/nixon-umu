use std::collections::BTreeSet;
use std::fs;

use anyhow::Result;

use crate::config::paths;

pub const DEFAULT: &str = "GE-Proton";

pub fn list() -> Result<Vec<String>> {
    let dir = paths::protons_dir()?;
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.path().is_dir() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    Ok(names)
}

const ENV_PREFIXES: &[&str] = &[
    "PROTON",
    "WINE",
    "DXVK",
    "VKD3D",
    "STEAM",
    "FEX",
    "ENABLE",
    "LOW_LATENCY",
    "PYROVEIL",
    "FSR",
    "MESA",
];

fn is_env_name(token: &str) -> bool {
    token
        .bytes()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        && ENV_PREFIXES.iter().any(|p| {
            token
                .strip_prefix(p)
                .is_some_and(|rest| rest.len() > 1 && rest.starts_with('_'))
        })
}

pub fn env_names(name: &str) -> BTreeSet<String> {
    let Ok(dir) = paths::protons_dir() else {
        return BTreeSet::new();
    };
    let Ok(script) = fs::read(dir.join(name).join("proton")) else {
        return BTreeSet::new();
    };
    String::from_utf8_lossy(&script)
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .filter(|t| is_env_name(t))
        .map(str::to_owned)
        .collect()
}
