use std::io::{self, IsTerminal};
use std::path::PathBuf;

use anyhow::{Result, bail};
use inquire::{InquireError, Text};

use crate::config::{Config, paths};
use crate::prefix;

fn interactive() -> bool {
    io::stdin().is_terminal() && io::stdout().is_terminal()
}

pub fn needed(config: &Config) -> Result<bool> {
    Ok(interactive() && config.prefix_dir.is_none() && !paths::config_file()?.exists())
}

fn ask() -> Result<PathBuf> {
    let default = paths::default_prefixes_dir()?.display().to_string();
    let answer = Text::new("directory for prefixes:")
        .with_default(&default)
        .with_help_message("type a path, or press enter for the default")
        .prompt();
    match answer {
        Ok(answer) if answer.trim().is_empty() => Ok(PathBuf::from(default)),
        Ok(answer) => Ok(PathBuf::from(answer.trim())),
        Err(InquireError::OperationCanceled | InquireError::OperationInterrupted) => {
            bail!("setup cancelled, nothing was saved")
        }
        Err(e) => Err(e.into()),
    }
}

pub fn run(config: &mut Config, path: Option<PathBuf>) -> Result<()> {
    let path = match path {
        Some(path) => path,
        None if interactive() => ask()?,
        None => bail!("no terminal to ask in, use `nixon-umu setup <path-to-dir>`"),
    };
    if path.as_os_str().is_empty() {
        bail!("the directory can't be empty");
    }
    let dir = std::path::absolute(paths::expand_home(&path)?)?;
    prefix::ensure_dir(&dir)?;
    prefix::set_dir(config, Some(dir))?;
    println!(
        "\nrun a game with `nixon-umu <path-to-exe>`, or add a shortcut with `nixon-umu shortcut add name=<name> exe=<path-to-exe>`"
    );
    Ok(())
}
