mod completion;
mod config;
mod edit;
mod env;
mod options;
mod prefix;
mod proton;
mod runner;
mod setting;
mod setup;
mod shortcut;
mod umu;

use std::ffi::OsString;
use std::io::{self, IsTerminal};
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Result, bail};
use clap::{CommandFactory, Parser, Subcommand, ValueHint};
use clap_complete::env::{Bash, Elvish, Fish, Powershell, Shells};
use clap_complete::{ArgValueCandidates, ArgValueCompleter, CompleteEnv};

use completion::FixedZsh;

use config::Config;
use options::Selection;
use setting::Setting;

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    #[command(about = "Choose where prefixes are stored")]
    Setup {
        #[arg(value_hint = ValueHint::DirPath)]
        path: Option<PathBuf>,
    },
    /// Run a shortcut
    Run {
        #[arg(add = ArgValueCandidates::new(shortcut::names))]
        name: String,
        #[arg(short = 'n', long)]
        dry_run: bool,
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Quick-run an exe
    Exec {
        #[arg(value_hint = ValueHint::FilePath)]
        exe: PathBuf,
        /// prefix or proton
        #[arg(value_name = "KEY=VALUE", add = ArgValueCompleter::new(setting::exec_settings))]
        settings: Vec<Setting>,
        #[arg(short = 'n', long)]
        dry_run: bool,
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Edit the config file in $EDITOR
    Edit,
    /// Manage shortcuts
    #[command(subcommand)]
    Shortcut(ShortcutCmd),
    /// Manage prefixes
    #[command(subcommand)]
    Prefix(PrefixCmd),
    /// Manage protons
    #[command(subcommand)]
    Proton(ProtonCmd),
    /// Manage options
    #[command(subcommand)]
    Option(OptionCmd),
}

#[derive(Subcommand)]
enum ShortcutCmd {
    /// Add a shortcut
    Add {
        /// name and exe (required), prefix, game-id, args or env.KEY
        #[arg(required = true, value_name = "KEY=VALUE", add = ArgValueCompleter::new(setting::new_shortcut_settings))]
        settings: Vec<Setting>,
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Change shortcut settings
    Set {
        #[arg(add = ArgValueCandidates::new(shortcut::names))]
        name: String,
        /// exe, prefix, game-id, args or env.KEY
        #[arg(required = true, value_name = "KEY=VALUE", add = ArgValueCompleter::new(setting::shortcut_settings))]
        settings: Vec<Setting>,
    },
    /// Clear shortcut settings
    Unset {
        #[arg(add = ArgValueCandidates::new(shortcut::names))]
        name: String,
        /// args or env.KEY
        #[arg(required = true, value_name = "KEY", add = ArgValueCompleter::new(setting::shortcut_unset_keys))]
        keys: Vec<String>,
    },
    /// Turn options on or set their values
    Use {
        #[arg(add = ArgValueCandidates::new(shortcut::names))]
        name: String,
        #[arg(required = true, value_name = "OPTION[=VALUE]", add = ArgValueCompleter::new(options::selectable))]
        options: Vec<Selection>,
    },
    /// Remove options (so they are inherited again)
    Drop {
        #[arg(add = ArgValueCandidates::new(shortcut::names))]
        name: String,
        #[arg(required = true, value_name = "OPTION", add = ArgValueCandidates::new(shortcut::option_names))]
        options: Vec<String>,
    },
    /// Show a shortcut
    Show {
        #[arg(add = ArgValueCandidates::new(shortcut::names))]
        name: String,
    },
    /// Rename a shortcut
    Rename {
        #[arg(add = ArgValueCandidates::new(shortcut::names))]
        name: String,
        new_name: String,
    },
    /// Remove a shortcut
    Remove {
        #[arg(add = ArgValueCandidates::new(shortcut::names))]
        name: String,
    },
    /// Manage a shortcut's game-id
    #[command(subcommand)]
    GameId(GameIdCmd),
    /// List shortcuts
    List,
}

#[derive(Subcommand)]
enum GameIdCmd {
    /// Search the umu database for a game-id, if none is set
    Add {
        #[arg(add = ArgValueCandidates::new(shortcut::names))]
        name: String,
        /// Search text (defaults to the shortcut name)
        query: Option<String>,
    },
    /// Search the umu database and replace the game-id
    Update {
        #[arg(add = ArgValueCandidates::new(shortcut::names))]
        name: String,
        /// Search text (defaults to the shortcut name)
        query: Option<String>,
    },
    /// Reset the game-id to the default
    Delete {
        #[arg(add = ArgValueCandidates::new(shortcut::names))]
        name: String,
    },
}

#[derive(Subcommand)]
enum PrefixCmd {
    /// Create a prefix
    Add {
        /// name (required), proton or env.KEY
        #[arg(required = true, value_name = "KEY=VALUE", add = ArgValueCompleter::new(setting::new_prefix_settings))]
        settings: Vec<Setting>,
    },
    /// Change prefix settings
    Set {
        #[arg(add = ArgValueCandidates::new(prefix::names))]
        name: String,
        /// proton or env.KEY
        #[arg(required = true, value_name = "KEY=VALUE", add = ArgValueCompleter::new(setting::prefix_settings))]
        settings: Vec<Setting>,
    },
    /// Clear prefix settings
    Unset {
        #[arg(add = ArgValueCandidates::new(prefix::names))]
        name: String,
        /// proton or env.KEY
        #[arg(required = true, value_name = "KEY", add = ArgValueCompleter::new(setting::prefix_unset_keys))]
        keys: Vec<String>,
    },
    /// Turn options on or set their values
    Use {
        #[arg(add = ArgValueCandidates::new(prefix::names))]
        name: String,
        #[arg(required = true, value_name = "OPTION[=VALUE]", add = ArgValueCompleter::new(options::selectable))]
        options: Vec<Selection>,
    },
    /// Remove options
    Drop {
        #[arg(add = ArgValueCandidates::new(prefix::names))]
        name: String,
        #[arg(required = true, value_name = "OPTION", add = ArgValueCandidates::new(prefix::option_names))]
        options: Vec<String>,
    },
    /// Show a prefix
    Show {
        #[arg(add = ArgValueCandidates::new(prefix::names))]
        name: String,
    },
    /// Show or set the prefix used when quick-running an exe
    Default {
        #[arg(add = ArgValueCandidates::new(prefix::names))]
        name: Option<String>,
        /// Go back to umu-default
        #[arg(long, conflicts_with = "name")]
        reset: bool,
    },
    /// Show or set the directory prefixes are stored in
    Dir {
        /// New prefix directory
        #[arg(value_hint = ValueHint::DirPath)]
        path: Option<PathBuf>,
        /// Use the default directory (~/Games/umu)
        #[arg(long)]
        default: bool,
    },
    /// List prefixes
    List,
}

#[derive(Subcommand)]
enum ProtonCmd {
    /// Show or set the proton used when quick-running an exe
    Default {
        #[arg(add = ArgValueCandidates::new(proton::names))]
        name: Option<String>,
        /// Go back to GE-Proton
        #[arg(long, conflicts_with = "name")]
        reset: bool,
    },
    /// List protons
    List,
}

#[derive(Subcommand)]
enum OptionCmd {
    /// List available options
    List,
}

fn main() -> ExitCode {
    CompleteEnv::with_factory(|| completion::without_used_flags(&Cli::command()))
        .shells(Shells(&[&Bash, &Elvish, &Fish, &Powershell, &FixedZsh]))
        .complete();
    if let Err(e) = run(Cli::parse_from(args()).command) {
        eprintln!("error: {e:#}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn is_command(name: &str) -> bool {
    name == "help" || Cli::command().find_subcommand(name).is_some()
}

fn args() -> Vec<OsString> {
    let mut args: Vec<OsString> = std::env::args_os().collect();
    let implicit_exec = args
        .get(1)
        .and_then(|a| a.to_str())
        .is_some_and(|a| !a.starts_with('-') && !is_command(a));
    if implicit_exec {
        args.insert(1, "exec".into());
    }
    args
}

fn check_name(name: &str) -> Result<()> {
    if name.is_empty() || name.starts_with('-') || is_command(name) {
        bail!("{name:?} can't be used as a shortcut name");
    }
    Ok(())
}

fn take_name(settings: &mut Vec<Setting>) -> Result<String> {
    let (mut names, rest): (Vec<_>, Vec<_>) = std::mem::take(settings)
        .into_iter()
        .partition(|s| s.key == "name");
    *settings = rest;
    match (names.pop(), names.is_empty()) {
        (Some(name), true) => Ok(name.value),
        (None, _) => bail!("missing name=<name>"),
        _ => bail!("name= was given more than once"),
    }
}

fn run(command: Option<Cmd>) -> Result<()> {
    let mut config = Config::load()?;

    let first_use = match &command {
        None => true,
        Some(Cmd::Exec { exe, dry_run, .. }) => {
            !dry_run && config::paths::expand_home(exe)?.exists()
        }
        Some(Cmd::Shortcut(ShortcutCmd::Add { .. }) | Cmd::Prefix(PrefixCmd::Add { .. })) => true,
        _ => false,
    };
    if first_use && setup::needed(&config)? {
        setup::run(&mut config, None)?;
        if command.is_none() {
            return Ok(());
        }
    }

    match command {
        Some(Cmd::Setup { path }) => setup::run(&mut config, path),
        None => {
            if io::stdin().is_terminal() && io::stdout().is_terminal() {
                shortcut::pick(&config)
            } else {
                Ok(Cli::command().print_help()?)
            }
        }
        Some(Cmd::Run {
            name,
            dry_run,
            args,
        }) => shortcut::run(&config, &name, &args, dry_run),
        Some(Cmd::Exec {
            exe,
            settings,
            dry_run,
            args,
        }) => shortcut::quick_run(&config, &exe, settings, &args, dry_run),
        Some(Cmd::Edit) => edit::run(),
        Some(Cmd::Shortcut(cmd)) => match cmd {
            ShortcutCmd::Add { mut settings, args } => {
                let name = take_name(&mut settings)?;
                check_name(&name)?;
                shortcut::add(&mut config, name, settings, args)
            }
            ShortcutCmd::Set { name, settings } => shortcut::set(&mut config, &name, settings),
            ShortcutCmd::Unset { name, keys } => shortcut::unset(&mut config, &name, keys),
            ShortcutCmd::Use { name, options } => {
                shortcut::use_options(&mut config, &name, options)
            }
            ShortcutCmd::Drop { name, options } => {
                shortcut::drop_options(&mut config, &name, options)
            }
            ShortcutCmd::Show { name } => shortcut::show(&config, &name),
            ShortcutCmd::Rename { name, new_name } => {
                check_name(&new_name)?;
                shortcut::rename(&mut config, &name, &new_name)
            }
            ShortcutCmd::Remove { name } => shortcut::remove(&mut config, &name),
            ShortcutCmd::GameId(cmd) => match cmd {
                GameIdCmd::Add { name, query } => shortcut::game_id_add(&mut config, &name, query),
                GameIdCmd::Update { name, query } => {
                    shortcut::game_id_update(&mut config, &name, query)
                }
                GameIdCmd::Delete { name } => shortcut::game_id_delete(&mut config, &name),
            },
            ShortcutCmd::List => {
                shortcut::list(&config);
                if config.shortcuts.is_empty() {
                    eprintln!("{}", shortcut::NONE);
                }
                Ok(())
            }
        },
        Some(Cmd::Prefix(cmd)) => match cmd {
            PrefixCmd::Add { mut settings } => {
                let name = take_name(&mut settings)?;
                prefix::add(&mut config, &name, settings)
            }
            PrefixCmd::Set { name, settings } => prefix::set(&mut config, &name, settings),
            PrefixCmd::Unset { name, keys } => prefix::unset(&mut config, &name, keys),
            PrefixCmd::Use { name, options } => prefix::use_options(&mut config, &name, options),
            PrefixCmd::Drop { name, options } => prefix::drop_options(&mut config, &name, options),
            PrefixCmd::Show { name } => prefix::show(&config, &name),
            PrefixCmd::Default { name, reset } => prefix::set_default(&mut config, name, reset),
            PrefixCmd::Dir { path, default } => {
                let path = match (default, path) {
                    (true, None) => Some(config::paths::default_prefixes_dir()?),
                    (true, Some(_)) => bail!("--default can't be used with a path"),
                    (false, path) => path,
                };
                prefix::set_dir(&mut config, path)
            }
            PrefixCmd::List => {
                let names = prefix::list(&config)?;
                if names.is_empty() {
                    eprintln!("{}", prefix::NONE);
                }
                for name in names {
                    println!("{name}");
                }
                Ok(())
            }
        },
        Some(Cmd::Option(OptionCmd::List)) => {
            options::list();
            Ok(())
        }
        Some(Cmd::Proton(ProtonCmd::Default { name, reset })) => {
            proton::set_default(&mut config, name, reset)
        }
        Some(Cmd::Proton(ProtonCmd::List)) => {
            let names = proton::list()?;
            if names.is_empty() {
                eprintln!("{}", proton::NONE);
            }
            for name in names {
                println!("{name}");
            }
            Ok(())
        }
    }
}
