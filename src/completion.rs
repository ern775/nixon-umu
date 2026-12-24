use std::ffi::OsString;
use std::io::{self, Write};
use std::path::Path;

use clap::{ArgAction, Command};
use clap_complete::env::{EnvCompleter, Zsh};

pub fn words() -> (Vec<String>, String) {
    let mut words: Vec<String> = std::env::args_os()
        .skip_while(|a| a != "--")
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let index = std::env::var("_CLAP_COMPLETE_INDEX")
        .ok()
        .and_then(|i| i.parse().ok())
        .unwrap_or(words.len().saturating_sub(1));
    let current = words.get(index).cloned().unwrap_or_default();
    words.truncate(index);
    (words, current)
}

pub fn without_used_flags(cmd: &Command) -> Command {
    let (typed, current) = words();
    filter_flags(cmd, &|arg| {
        let is_switch = matches!(arg.get_action(), ArgAction::SetTrue);
        let used = typed.iter().any(|word| {
            arg.get_long().is_some_and(|l| *word == format!("--{l}"))
                || arg.get_short().is_some_and(|s| *word == format!("-{s}"))
        });
        !is_switch || (current.starts_with('-') && !used)
    })
}

fn filter_flags(cmd: &Command, keep: &dyn Fn(&clap::Arg) -> bool) -> Command {
    let mut out = Command::new(cmd.get_name().to_owned())
        .disable_help_flag(true)
        .disable_version_flag(true)
        .disable_help_subcommand(true)
        .args(cmd.get_arguments().filter(|a| keep(a)).cloned())
        .subcommands(cmd.get_subcommands().map(|sub| filter_flags(sub, keep)));
    if let Some(about) = cmd.get_about() {
        out = out.about(about.clone());
    }
    out
}

pub struct FixedZsh;

impl EnvCompleter for FixedZsh {
    fn name(&self) -> &'static str {
        Zsh.name()
    }

    fn is(&self, name: &str) -> bool {
        Zsh.is(name)
    }

    fn write_registration(
        &self,
        var: &str,
        name: &str,
        bin: &str,
        completer: &str,
        buf: &mut dyn Write,
    ) -> io::Result<()> {
        let mut script = Vec::new();
        Zsh.write_registration(var, name, bin, completer, &mut script)?;
        let script = String::from_utf8_lossy(&script)
            .replace(r#""${words[@]}""#, r#""${(@Q)words}""#)
            .replace("local -a other=()", "local -a other=() open=()")
            .replace(
                r#"else
                other+="#,
                r#"elif [[ "$value" == *= || "$value" == env. ]]; then
                open+=("$completion")
            else
                other+="#,
            )
            .replace(
                "[[ -n $other ]]",
                "[[ -n $open ]] && _describe -V 'values' open -S ''\n        [[ -n $other ]]",
            );
        let function = format!("_clap_dynamic_completer_{}", name.replace('-', "_"));
        writeln!(
            buf,
            "{script}[[ $funcstack[1] != _{name} ]] || {function} \"$@\""
        )
    }

    fn write_complete(
        &self,
        cmd: &mut Command,
        args: Vec<OsString>,
        current_dir: Option<&Path>,
        buf: &mut dyn Write,
    ) -> io::Result<()> {
        Zsh.write_complete(cmd, args, current_dir, buf)
    }
}
