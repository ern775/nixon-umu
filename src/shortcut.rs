use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use clap_complete::CompletionCandidate;
use inquire::{InquireError, Select};
use serde::{Deserialize, Serialize};

use crate::config::{Config, paths};
use crate::env::{self, EnvMap, Origin};
use crate::options::{self, OptionMap, Selection};
use crate::setting::{self, Setting};
use crate::{prefix, proton, runner, umu};

pub const NONE: &str = "no shortcuts yet
  add one:     nixon-umu shortcut add name=<name> exe=<path-to-exe>
  or run once: nixon-umu <path-to-exe>";

#[derive(Serialize, Deserialize)]
pub struct Shortcut {
    #[serde(skip)]
    pub name: String,
    pub exe: PathBuf,
    #[serde(default = "default_prefix", skip_serializing_if = "is_default_prefix")]
    pub prefix: String,
    #[serde(
        default = "default_game_id",
        skip_serializing_if = "is_default_game_id"
    )]
    pub game_id: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    #[serde(
        default,
        with = "options::flags",
        skip_serializing_if = "OptionMap::is_empty"
    )]
    pub options: OptionMap,
    #[serde(default, skip_serializing_if = "EnvMap::is_empty")]
    pub env: EnvMap,
}

fn default_prefix() -> String {
    prefix::DEFAULT.to_owned()
}

fn is_default_prefix(name: &str) -> bool {
    name == prefix::DEFAULT
}

fn default_game_id() -> String {
    umu::DEFAULT.to_owned()
}

fn is_default_game_id(id: &str) -> bool {
    id == umu::DEFAULT
}

fn updated(name: &str) -> String {
    format!("updated shortcut {name:?}")
}

fn find<'a>(config: &'a Config, name: &str) -> Option<&'a Shortcut> {
    config
        .shortcuts
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case(name))
}

fn unknown(config: &Config, name: &str) -> anyhow::Error {
    if config.shortcuts.is_empty() {
        anyhow!(NONE)
    } else {
        anyhow!("unknown shortcut {name:?}, see `nixon-umu shortcut list`")
    }
}

fn position(config: &Config, name: &str) -> Result<usize> {
    config
        .shortcuts
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| unknown(config, name))
}

fn get<'a>(config: &'a Config, name: &str) -> Result<&'a Shortcut> {
    find(config, name).ok_or_else(|| unknown(config, name))
}

fn get_mut<'a>(config: &'a mut Config, name: &str) -> Result<&'a mut Shortcut> {
    let i = position(config, name)?;
    Ok(&mut config.shortcuts[i])
}

fn canonical(exe: &Path) -> Result<PathBuf> {
    // shells don't expand `~` after `exe=`
    let exe = paths::expand_home(exe)?;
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
    let shortcut = get(config, name)?;
    let proton = prefix::proton(config, &shortcut.prefix).unwrap_or(proton::DEFAULT);
    let prefix = prefix::prefix_path(config, &shortcut.prefix)?;
    runner::run(
        shortcut,
        &prefix,
        proton,
        &env::resolve(config, shortcut),
        extra_args,
        dry_run,
    )
}

pub fn quick_run(
    config: &Config,
    exe: &Path,
    settings: Vec<Setting>,
    extra_args: &[String],
    dry_run: bool,
) -> Result<()> {
    let exe = canonical(exe)?;
    let mut prefix_name = None;
    let mut proton_name = None;
    for Setting { key, value } in settings {
        match key.as_str() {
            "prefix" => {
                prefix::check_name(&value)?;
                prefix_name = Some(value);
            }
            "proton" => {
                proton::check_installed(&value)?;
                proton_name = Some(value);
            }
            _ => bail!("unknown key {key:?} (prefix, proton)"),
        }
    }
    let shortcut = Shortcut {
        name: exe.display().to_string(),
        exe,
        prefix: prefix_name.unwrap_or_else(|| config.quick_run_prefix().to_owned()),
        game_id: umu::DEFAULT.to_owned(),
        args: Vec::new(),
        options: OptionMap::new(),
        env: EnvMap::new(),
    };
    let proton = proton_name
        .as_deref()
        .or_else(|| prefix::proton(config, &shortcut.prefix))
        .unwrap_or(config.quick_run_proton());
    let prefix = prefix::prefix_path(config, &shortcut.prefix)?;
    if !dry_run {
        prefix::ensure_auto(config, &shortcut.prefix)?;
    }
    runner::run(
        &shortcut,
        &prefix,
        proton,
        &env::resolve(config, &shortcut),
        extra_args,
        dry_run,
    )
}

pub fn pick(config: &Config) -> Result<()> {
    if config.shortcuts.is_empty() {
        bail!(NONE);
    }
    let items = config
        .shortcuts
        .iter()
        .map(|s| format!("{}  ({})", s.name, s.prefix))
        .collect();
    let choice = match Select::new("run", items).raw_prompt() {
        Ok(choice) => choice,
        Err(InquireError::OperationCanceled | InquireError::OperationInterrupted) => {
            return Ok(());
        }
        Err(e) => return Err(e.into()),
    };
    run(config, &config.shortcuts[choice.index].name, &[], false)
}

pub fn list(config: &Config) {
    for s in &config.shortcuts {
        println!("{}\t{}\t{}", s.name, s.prefix, s.exe.display());
    }
}

pub fn show(config: &Config, name: &str) -> Result<()> {
    let shortcut = get(config, name)?;
    println!("exe={}", shortcut.exe.display());
    println!("prefix={}", shortcut.prefix);
    println!("game-id={}", shortcut.game_id);
    if !shortcut.args.is_empty() {
        let args = shlex::try_join(shortcut.args.iter().map(String::as_str))?;
        println!("args={args}");
    }
    match prefix::proton(config, &shortcut.prefix) {
        Some(proton) => println!("proton={proton}\t(prefix {})", shortcut.prefix),
        None => println!("proton={}\t(default)", proton::DEFAULT),
    }
    for (name, (value, origin)) in env::resolve_options(config, shortcut) {
        println!("{name}={value}\t({})", origin_label(origin, shortcut));
    }
    for (k, (v, origin)) in env::resolve_env(config, shortcut) {
        println!("env.{k}={v}\t({})", origin_label(origin, shortcut));
    }
    Ok(())
}

fn origin_label(origin: Origin, shortcut: &Shortcut) -> String {
    match origin {
        Origin::Prefix => format!("prefix {}", shortcut.prefix),
        Origin::Shortcut => "shortcut".to_owned(),
    }
}

fn assign(shortcut: &mut Shortcut, Setting { key, value }: Setting) -> Result<()> {
    match key.as_str() {
        "exe" => shortcut.exe = canonical(Path::new(&value))?,
        "prefix" => {
            prefix::check_name(&value)?;
            shortcut.prefix = value;
        }
        "game-id" => shortcut.game_id = value,
        "args" => shortcut.args = shlex::split(&value).context("unbalanced quotes in args")?,
        _ => {
            let Some(var) = key.strip_prefix("env.") else {
                bail!("unknown key {key:?} (exe, prefix, game-id, args, env.<key>)");
            };
            env::check(var, &value)?;
            shortcut.env.insert(var.to_owned(), value);
        }
    }
    Ok(())
}

pub fn add(
    config: &mut Config,
    name: String,
    settings: Vec<Setting>,
    args: Vec<String>,
) -> Result<()> {
    if find(config, &name).is_some() {
        bail!("shortcut {name:?} already exists");
    }
    if !settings.iter().any(|s| s.key == "exe") {
        bail!("missing exe=<path-to-exe>");
    }
    let message = format!("added shortcut {name:?}");
    let mut shortcut = Shortcut {
        name,
        exe: PathBuf::new(),
        prefix: prefix::DEFAULT.to_owned(),
        game_id: umu::DEFAULT.to_owned(),
        args,
        options: OptionMap::new(),
        env: EnvMap::new(),
    };
    let has_game_id = settings.iter().any(|s| s.key == "game-id");
    for setting in settings {
        assign(&mut shortcut, setting)?;
    }
    if !has_game_id && io::stdin().is_terminal() && io::stdout().is_terminal() {
        match fetch_game_id(config, &shortcut, None) {
            Ok(Some(id)) => shortcut.game_id = id,
            Ok(None) => {}
            Err(e) => eprintln!("warning: {e:#}, using {}", umu::DEFAULT),
        }
    }
    prefix::ensure_auto(config, prefix::DEFAULT)?;
    config.shortcuts.push(shortcut);
    config.save_with(message)
}

pub fn set(config: &mut Config, name: &str, settings: Vec<Setting>) -> Result<()> {
    let shortcut = get_mut(config, name)?;
    for setting in settings {
        assign(shortcut, setting)?;
    }
    config.save_with(updated(name))
}

pub fn unset(config: &mut Config, name: &str, keys: Vec<String>) -> Result<()> {
    let shortcut = get_mut(config, name)?;
    for key in keys {
        if key == "args" {
            shortcut.args.clear();
        } else if let Some(var) = key.strip_prefix("env.") {
            env::unset(&mut shortcut.env, var);
        } else {
            bail!("can't unset {key:?} (args, env.<key>)");
        }
    }
    config.save_with(updated(name))
}

pub fn use_options(config: &mut Config, name: &str, selections: Vec<Selection>) -> Result<()> {
    let shortcut = get_mut(config, name)?;
    options::select(&mut shortcut.options, selections)?;
    config.save_with(updated(name))
}

pub fn drop_options(config: &mut Config, name: &str, names: Vec<String>) -> Result<()> {
    let shortcut = get_mut(config, name)?;
    options::deselect(&mut shortcut.options, names);
    config.save_with(updated(name))
}

pub fn option_names() -> Vec<CompletionCandidate> {
    let config = Config::load().unwrap_or_default();
    let shortcut = setting::typed_name("drop").and_then(|name| find(&config, &name));
    options::deselectable(shortcut.map(|s| &s.options))
}

pub fn rename(config: &mut Config, name: &str, new_name: &str) -> Result<()> {
    let taken = config
        .shortcuts
        .iter()
        .any(|s| s.name.eq_ignore_ascii_case(new_name) && !s.name.eq_ignore_ascii_case(name));
    if taken {
        bail!("shortcut {new_name:?} already exists");
    }
    get_mut(config, name)?.name = new_name.to_owned();
    config.save_with(format!("renamed shortcut {name:?} to {new_name:?}"))
}

pub fn remove(config: &mut Config, name: &str) -> Result<()> {
    let i = position(config, name)?;
    config.shortcuts.remove(i);
    config.save_with(format!("removed shortcut {name:?}"))
}

fn fetch_game_id(
    config: &Config,
    shortcut: &Shortcut,
    query: Option<String>,
) -> Result<Option<String>> {
    let proton = prefix::proton(config, &shortcut.prefix).unwrap_or(proton::DEFAULT);
    let query = query.unwrap_or_else(|| shortcut.name.clone());
    let Some(proton) = proton::installed(proton)? else {
        bail!(
            "{proton} isn't downloaded yet, run a game once, then `nixon-umu shortcut game-id add <name>`"
        );
    };
    umu::pick(&proton, &query)
}

pub fn game_id_update(config: &mut Config, name: &str, query: Option<String>) -> Result<()> {
    if let Some(id) = fetch_game_id(config, get(config, name)?, query)? {
        get_mut(config, name)?.game_id = id.clone();
        config.save_with(format!("game-id of {name:?} set to {id}"))?;
    }
    Ok(())
}

pub fn game_id_add(config: &mut Config, name: &str, query: Option<String>) -> Result<()> {
    let current = &get(config, name)?.game_id;
    if current != umu::DEFAULT {
        bail!("{name:?} already has game-id {current}, use update");
    }
    game_id_update(config, name, query)
}

pub fn game_id_delete(config: &mut Config, name: &str) -> Result<()> {
    get_mut(config, name)?.game_id = umu::DEFAULT.to_owned();
    config.save_with(format!("game-id of {name:?} reset to {}", umu::DEFAULT))
}
