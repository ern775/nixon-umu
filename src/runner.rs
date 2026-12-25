use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::env::EnvMap;
use crate::prefix;
use crate::shortcut::Shortcut;

pub fn run(
    shortcut: &Shortcut,
    prefix: &Path,
    proton: &str,
    env: &EnvMap,
    extra_args: &[String],
    dry_run: bool,
) -> Result<()> {
    let mut cmd = Command::new("umu-run");
    cmd.arg(&shortcut.exe)
        .args(&shortcut.args)
        .args(extra_args)
        .env("WINEPREFIX", prefix)
        .env("GAMEID", &shortcut.game_id)
        .env("PROTONPATH", proton);
    cmd.envs(env);

    if dry_run {
        println!("{cmd:?}");
        return Ok(());
    }

    prefix::ensure_dir(prefix)?;
    let status = match cmd.status() {
        Err(e) if e.kind() == ErrorKind::NotFound => {
            bail!("umu-run not found, install umu-launcher and make sure it's in PATH")
        }
        status => status.context("failed to run umu-run")?,
    };
    if !status.success() {
        bail!("umu-run exited with {status}");
    }
    Ok(())
}
