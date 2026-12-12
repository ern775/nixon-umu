use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::env::EnvMap;
use crate::prefix;
use crate::shortcut::Shortcut;

pub fn run(
    shortcut: &Shortcut,
    proton: &str,
    env: &EnvMap,
    extra_args: &[String],
    dry_run: bool,
) -> Result<()> {
    let prefix = prefix::prefix_path(&shortcut.prefix)?;

    let mut cmd = Command::new("umu-run");
    cmd.arg(&shortcut.exe)
        .args(&shortcut.args)
        .args(extra_args)
        .env("WINEPREFIX", &prefix)
        .env("GAMEID", &shortcut.game_id)
        .env("PROTONPATH", proton);
    cmd.envs(env);
    if let Some(dir) = shortcut.exe.parent() {
        cmd.current_dir(dir);
    }

    if dry_run {
        println!("{cmd:?}");
        return Ok(());
    }

    prefix::ensure_dir(&prefix)?;
    let status = cmd.status().context("failed to run umu-run")?;
    if !status.success() {
        bail!("umu-run exited with {status}");
    }
    Ok(())
}
