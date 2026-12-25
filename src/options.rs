use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::str::FromStr;

use anyhow::{Error, Result, bail};
use clap_complete::CompletionCandidate;

use crate::completion;

pub type OptionMap = BTreeMap<String, String>;

const ON: &str = "on";
const OFF: &str = "off";

pub mod flags {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::{OFF, ON, OptionMap};

    #[derive(Serialize, Deserialize)]
    #[serde(untagged)]
    enum Stored {
        Flag(bool),
        Value(String),
    }

    pub fn serialize<S: Serializer>(options: &OptionMap, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(options.iter().map(|(name, value)| {
            let stored = match value.as_str() {
                ON => Stored::Flag(true),
                OFF => Stored::Flag(false),
                _ => Stored::Value(value.clone()),
            };
            (name, stored)
        }))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<OptionMap, D::Error> {
        Ok(BTreeMap::<String, Stored>::deserialize(deserializer)?
            .into_iter()
            .map(|(name, stored)| {
                let value = match stored {
                    Stored::Flag(true) => ON.to_owned(),
                    Stored::Flag(false) => OFF.to_owned(),
                    Stored::Value(value) => value,
                };
                (name, value)
            })
            .collect())
    }
}

pub enum Kind {
    Flag,
    Choice(&'static [&'static str]),
    Free,
}

pub struct OptionDef {
    pub name: &'static str,
    pub about: &'static str,
    pub vars: &'static [&'static str],
    pub kind: Kind,
}

pub const CATALOG: &[OptionDef] = &[
    OptionDef {
        name: "force-igpu",
        about: "use iGPU for rendering",
        vars: &["MESA_VK_DEVICE_SELECT_FORCE_DEFAULT_DEVICE"],
        kind: Kind::Flag,
    },
    OptionDef {
        name: "wayland",
        about: "use native Wayland instead of XWayland",
        vars: &["PROTON_ENABLE_WAYLAND"],
        kind: Kind::Flag,
    },
    OptionDef {
        name: "hdr",
        about: "enable HDR, needs wayland",
        vars: &["PROTON_ENABLE_HDR"],
        kind: Kind::Flag,
    },
    OptionDef {
        name: "mangohud",
        about: "show the MangoHud overlay",
        vars: &["MANGOHUD"],
        kind: Kind::Flag,
    },
    OptionDef {
        name: "winedebug",
        about: "Wine debug channels, like -all",
        vars: &["WINEDEBUG"],
        kind: Kind::Free,
    },
    OptionDef {
        name: "vkd3d-feature-level",
        about: "force the Direct3D 12 feature level",
        vars: &["VKD3D_FEATURE_LEVEL"],
        kind: Kind::Choice(&["11_0", "11_1", "12_0", "12_1", "12_2"]),
    },
];

pub fn find(name: &str) -> Option<&'static OptionDef> {
    CATALOG.iter().find(|def| def.name == name)
}

#[derive(Clone, Debug)]
pub struct Selection {
    pub name: String,
    pub value: Option<String>,
}

impl FromStr for Selection {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        let (name, value) = match s.split_once('=') {
            Some((name, value)) => (name, Some(value.to_owned())),
            None => (s, None),
        };
        if name.is_empty() {
            bail!("expected <option> or <option>=<value>, got {s:?}");
        }
        Ok(Self {
            name: name.to_owned(),
            value,
        })
    }
}

fn stored_value(def: &OptionDef, value: Option<&str>) -> Result<String> {
    let name = def.name;
    match (&def.kind, value) {
        (_, Some(OFF)) => Ok(OFF.to_owned()),
        (Kind::Flag, None | Some(ON)) => Ok(ON.to_owned()),
        (Kind::Flag, Some(_)) => bail!("{name} is a flag, use {name} or {name}=off"),
        (Kind::Choice(allowed), Some(v)) if allowed.contains(&v) => Ok(v.to_owned()),
        (Kind::Choice(allowed), _) => bail!("{name} takes one of: {}", allowed.join(", ")),
        (Kind::Free, Some(v)) => Ok(v.to_owned()),
        (Kind::Free, None) => bail!("{name} needs a value, like {name}=<value>"),
    }
}

pub fn select(options: &mut OptionMap, selections: Vec<Selection>) -> Result<()> {
    for Selection { name, value } in selections {
        let Some(def) = find(&name) else {
            bail!("unknown option {name:?} (see `nixon-umu option list`)");
        };
        options.insert(name, stored_value(def, value.as_deref())?);
    }
    Ok(())
}

pub fn deselect(options: &mut OptionMap, names: Vec<String>) {
    for name in names {
        if options.remove(&name).is_none() {
            eprintln!("{name} was not set");
        }
    }
}

pub fn validate(options: &OptionMap) -> Result<()> {
    for (name, value) in options {
        let Some(def) = find(name) else {
            bail!("unknown option {name:?}");
        };
        stored_value(def, Some(value))?;
    }
    Ok(())
}

pub fn env_vars(name: &str, value: &str) -> Vec<(String, String)> {
    let Some(def) = find(name) else {
        return Vec::new();
    };
    if value == OFF {
        return Vec::new();
    }
    let value = if matches!(def.kind, Kind::Flag) {
        "1"
    } else {
        value
    };
    def.vars
        .iter()
        .map(|var| (var.to_string(), value.to_owned()))
        .collect()
}

pub fn list() {
    for def in CATALOG {
        let name = match &def.kind {
            Kind::Flag => def.name.to_owned(),
            Kind::Choice(allowed) => format!("{}={}", def.name, allowed.join("|")),
            Kind::Free => format!("{}=<value>", def.name),
        };
        println!("{name}\t{}\t{}", def.vars.join(","), def.about);
    }
}

fn is_typed(name: &str) -> bool {
    completion::words()
        .0
        .iter()
        .any(|word| word.split('=').next() == Some(name))
}

pub fn selectable(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(current) = current.to_str() else {
        return Vec::new();
    };
    let Some((name, partial)) = current.split_once('=') else {
        return CATALOG
            .iter()
            .filter(|def| def.name.starts_with(current) && !is_typed(def.name))
            .map(|def| {
                let name = match def.kind {
                    Kind::Flag => def.name.to_owned(),
                    _ => format!("{}=", def.name),
                };
                CompletionCandidate::new(name).help(Some(def.about.into()))
            })
            .collect();
    };
    let values: Vec<&str> = match find(name).map(|def| &def.kind) {
        Some(Kind::Flag) => vec![ON, OFF],
        Some(Kind::Choice(allowed)) => allowed.iter().copied().chain([OFF]).collect(),
        _ => Vec::new(),
    };
    values
        .into_iter()
        .filter(|v| v.starts_with(partial))
        .map(|v| CompletionCandidate::new(format!("{name}={v}")))
        .collect()
}

pub fn deselectable(current: Option<&OptionMap>) -> Vec<CompletionCandidate> {
    let names: Vec<&str> = match current {
        Some(options) => options.keys().map(String::as_str).collect(),
        None => CATALOG.iter().map(|def| def.name).collect(),
    };
    names
        .into_iter()
        .filter(|name| !is_typed(name))
        .map(|name| CompletionCandidate::new(name.to_owned()))
        .collect()
}
