use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use inquire::Confirm;

use crate::config::{Config, paths};

pub fn run() -> Result<()> {
    let path = paths::config_file()?;
    if !path.exists() {
        Config::load()?;
    }
    let original = if path.exists() {
        fs::read_to_string(&path)?
    } else {
        String::new()
    };
    fs::create_dir_all(paths::config_dir()?)?;
    let tmp = path.with_file_name("config.edit.nix");
    fs::write(&tmp, &original)?;

    let edited = edit(&tmp, &original);
    fs::remove_file(&tmp).ok();

    match edited? {
        Some(text) => {
            fs::write(&path, text).with_context(|| format!("couldn't save {}", path.display()))?;
            println!("config saved");
        }
        None => println!("no changes"),
    }
    Ok(())
}

fn edit(tmp: &Path, original: &str) -> Result<Option<String>> {
    loop {
        open_editor(tmp)?;
        let text = fs::read_to_string(tmp)?;
        if text == original {
            return Ok(None);
        }
        match check(&text) {
            Ok(()) => return Ok(Some(text)),
            Err(e) => {
                eprintln!("error: {e:#}");
                if !Confirm::new("edit again?").with_default(true).prompt()? {
                    bail!("changes discarded");
                }
            }
        }
    }
}

fn check(text: &str) -> Result<()> {
    Config::parse(text)?.validate()
}

fn open_editor(path: &Path) -> Result<()> {
    let editor = std::env::var("VISUAL")
        .or_else(|_| std::env::var("EDITOR"))
        .unwrap_or_else(|_| "vi".to_owned());
    let mut parts = shlex::split(&editor).context("couldn't parse $EDITOR")?;
    if parts.is_empty() {
        bail!("$EDITOR is empty");
    }
    let program = parts.remove(0);
    let status = Command::new(&program)
        .args(parts)
        .arg(path)
        .status()
        .with_context(|| format!("couldn't run {program}"))?;
    if !status.success() {
        bail!("{program} exited with {status}");
    }
    Ok(())
}
