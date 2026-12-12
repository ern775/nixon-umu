mod config;
mod env;
mod prefix;
mod proton;
mod runner;
mod shortcut;

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::{ArgAction, Command, CommandFactory, Parser, Subcommand};
use clap_complete::{ArgValueCandidates, CompleteEnv};

use config::Config;
use env::{EnvVar, Target};
use shortcut::Shortcut;

#[derive(Parser)]
#[command(version, about)]
enum Cli {
    /// Run a shortcut
    Run {
        #[arg(add = ArgValueCandidates::new(shortcut::names))]
        name: String,
        #[arg(short = 'n', long)]
        dry_run: bool,
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// List available shortcuts
    List,
    /// Add a shortcut
    Add {
        name: String,
        /// Executable path
        #[arg(short, long)]
        exe: PathBuf,
        #[arg(short, long, default_value = "umu-default")]
        prefix: String,
        #[arg(short, long, default_value = "umu-default")]
        game_id: String,
        /// Environment variable for this shortcut
        #[arg(long = "env", value_name = "KEY=VALUE")]
        env: Vec<EnvVar>,
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Remove a shortcut
    Remove {
        #[arg(add = ArgValueCandidates::new(shortcut::names))]
        name: String,
    },
    /// Shortcut operations
    #[command(subcommand)]
    Shortcut(ShortcutCmd),
    /// Prefix operations
    #[command(subcommand)]
    Prefix(PrefixCmd),
    /// Proton operations
    #[command(subcommand)]
    Proton(ProtonCmd),
}

#[derive(Subcommand)]
enum ShortcutCmd {
    /// Rename a shortcut
    Rename {
        #[arg(add = ArgValueCandidates::new(shortcut::names))]
        name: String,
        new_name: String,
    },
    /// Change the executable of a shortcut
    Exe {
        #[arg(add = ArgValueCandidates::new(shortcut::names))]
        name: String,
        exe: PathBuf,
    },
    /// Change the prefix of a shortcut
    Prefix {
        #[arg(add = ArgValueCandidates::new(shortcut::names))]
        name: String,
        #[arg(add = ArgValueCandidates::new(prefix::names))]
        prefix: String,
    },
    /// Change the game id of a shortcut
    GameId {
        #[arg(add = ArgValueCandidates::new(shortcut::names))]
        name: String,
        game_id: String,
    },
    /// Replace the arguments of a shortcut, none to clear
    Args {
        #[arg(add = ArgValueCandidates::new(shortcut::names))]
        name: String,
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Environment variables of shortcut
    #[command(subcommand)]
    Env(ShortcutEnvCmd),
}

#[derive(Subcommand)]
enum PrefixCmd {
    /// Create a prefix
    Create {
        name: String,
        /// Proton to use for this prefix
        #[arg(long, add = ArgValueCandidates::new(proton::names))]
        proton: Option<String>,
        /// Environment variable for this prefix
        #[arg(long = "env", value_name = "KEY=VALUE")]
        env: Vec<EnvVar>,
    },
    /// List prefixes
    List,
    /// Set the proton for a prefix
    Proton {
        #[arg(add = ArgValueCandidates::new(prefix::names))]
        name: String,
        #[arg(add = ArgValueCandidates::new(proton::names))]
        proton: String,
    },
    /// Environment variables for a prefix
    #[command(subcommand)]
    Env(PrefixEnvCmd),
}

#[derive(Subcommand)]
enum ProtonCmd {
    /// List protons
    List,
}

enum EnvOp {
    Set(Vec<EnvVar>),
    Unset(Vec<String>),
    List,
}

macro_rules! env_cmd {
    ($enum:ident, $candidates:path) => {
        #[derive(Subcommand)]
        enum $enum {
            /// Set variables
            Set {
                #[arg(required = true, value_name = "KEY=VALUE")]
                vars: Vec<EnvVar>,
                #[arg(add = ArgValueCandidates::new($candidates))]
                name: String,
            },
            /// Remove variables
            Unset {
                #[arg(required = true, value_name = "KEY")]
                keys: Vec<String>,
                #[arg(add = ArgValueCandidates::new($candidates))]
                name: String,
            },
            /// List variables
            List {
                #[arg(add = ArgValueCandidates::new($candidates))]
                name: String,
            },
        }

        impl $enum {
            fn into_parts(self) -> (String, EnvOp) {
                match self {
                    Self::Set { vars, name } => (name, EnvOp::Set(vars)),
                    Self::Unset { keys, name } => (name, EnvOp::Unset(keys)),
                    Self::List { name } => (name, EnvOp::List),
                }
            }
        }
    };
}

env_cmd!(ShortcutEnvCmd, shortcut::names);
env_cmd!(PrefixEnvCmd, prefix::names);

fn main() -> ExitCode {
    CompleteEnv::with_factory(completion_command).complete();
    if let Err(e) = run(Cli::parse()) {
        eprintln!("error: {e:#}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn completion_command() -> Command {
    let cmd = Cli::command();
    let wants_flag = std::env::args_os()
        .last()
        .is_some_and(|a| a.as_encoded_bytes().starts_with(b"-"));
    if wants_flag { cmd } else { without_flags(&cmd) }
}

fn without_flags(cmd: &Command) -> Command {
    let is_switch = |a: &&clap::Arg| {
        matches!(
            a.get_action(),
            ArgAction::SetTrue | ArgAction::Help | ArgAction::Version
        )
    };
    let mut out = Command::new(cmd.get_name().to_owned())
        .disable_help_flag(true)
        .disable_version_flag(true)
        .disable_help_subcommand(true)
        .args(cmd.get_arguments().filter(|a| !is_switch(a)).cloned())
        .subcommands(cmd.get_subcommands().map(without_flags));
    if let Some(about) = cmd.get_about() {
        out = out.about(about.clone());
    }
    out
}

fn run(cli: Cli) -> Result<()> {
    let mut config = Config::load()?;

    match cli {
        Cli::Run {
            name,
            dry_run,
            args,
        } => shortcut::run(&config, &name, &args, dry_run),
        Cli::List => {
            shortcut::list(&config);
            Ok(())
        }
        Cli::Add {
            name,
            exe,
            prefix,
            game_id,
            env,
            args,
        } => shortcut::add(
            &mut config,
            Shortcut {
                name,
                exe,
                prefix,
                game_id,
                args,
                env: env.into_iter().map(|v| (v.key, v.value)).collect(),
            },
        ),
        Cli::Remove { name } => shortcut::remove(&mut config, &name),
        Cli::Shortcut(ShortcutCmd::Rename { name, new_name }) => {
            shortcut::rename(&mut config, &name, &new_name)
        }
        Cli::Shortcut(ShortcutCmd::Exe { name, exe }) => {
            shortcut::set_exe(&mut config, &name, &exe)
        }
        Cli::Shortcut(ShortcutCmd::Prefix { name, prefix }) => {
            shortcut::set_prefix(&mut config, &name, &prefix)
        }
        Cli::Shortcut(ShortcutCmd::GameId { name, game_id }) => {
            shortcut::set_game_id(&mut config, &name, &game_id)
        }
        Cli::Shortcut(ShortcutCmd::Args { name, args }) => {
            shortcut::set_args(&mut config, &name, args)
        }
        Cli::Shortcut(ShortcutCmd::Env(cmd)) => {
            let (name, op) = cmd.into_parts();
            run_env(&mut config, Target::Shortcut(&name), op)
        }
        Cli::Prefix(PrefixCmd::Create { name, proton, env }) => {
            prefix::create(&name)?;
            if let Some(proton) = proton {
                prefix::set_proton(&mut config, &name, &proton)?;
            }
            if !env.is_empty() {
                env::apply(&mut config, Target::Prefix(&name), env)?;
            }
            Ok(())
        }
        Cli::Prefix(PrefixCmd::List) => {
            for name in prefix::list()? {
                println!("{name}");
            }
            Ok(())
        }
        Cli::Prefix(PrefixCmd::Proton { name, proton }) => {
            prefix::set_proton(&mut config, &name, &proton)
        }
        Cli::Prefix(PrefixCmd::Env(cmd)) => {
            let (name, op) = cmd.into_parts();
            run_env(&mut config, Target::Prefix(&name), op)
        }
        Cli::Proton(ProtonCmd::List) => {
            for name in proton::list()? {
                println!("{name}");
            }
            Ok(())
        }
    }
}

fn run_env(config: &mut Config, target: Target<'_>, op: EnvOp) -> Result<()> {
    match op {
        EnvOp::Set(vars) => {
            for (key, old) in env::apply(config, target, vars)? {
                eprintln!("note: replaced {key} (was {old:?})");
            }
        }
        EnvOp::Unset(keys) => {
            for key in env::remove(config, target, &keys)? {
                eprintln!("note: {key} was not set");
            }
        }
        EnvOp::List => env::list(config, target)?,
    }
    Ok(())
}
