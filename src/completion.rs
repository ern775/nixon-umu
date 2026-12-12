use std::ffi::OsString;
use std::io::{self, Write};
use std::path::Path;

use clap::Command;
use clap_complete::env::{EnvCompleter, Zsh};

pub struct NixonZsh;

impl EnvCompleter for NixonZsh {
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
        Zsh.write_registration(var, name, bin, completer, buf)?;
        let name = name.replace('-', "_");
        let bin = shlex::try_quote(bin).unwrap_or(bin.into());
        writeln!(
            buf,
            "function _exe_path_{name}() {{
    if compset -P 'exe='; then _files; else _clap_dynamic_completer_{name} \"$@\"; fi
}}
compdef _exe_path_{name} {bin}"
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
