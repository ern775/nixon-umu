mod config;
mod prefix;
mod runner;
mod shortcut;

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::{ArgAction, Command, CommandFactory, Parser, Subcommand};
use clap_complete::{ArgValueCandidates, CompleteEnv};

use config::Config;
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
        #[arg(short, long)]
        exe: PathBuf,
        #[arg(short, long, default_value = "umu-default")]
        prefix: String,
        #[arg(short, long, default_value = "umu-default")]
        game_id: String,
        #[arg(long, default_value = "GE-Proton")]
        proton: String,
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Remove a shortcut
    Remove {
        #[arg(add = ArgValueCandidates::new(shortcut::names))]
        name: String,
    },
    /// Prefix operations
    #[command(subcommand)]
    Prefix(PrefixCmd),
}

#[derive(Subcommand)]
enum PrefixCmd {
    /// Create a prefix
    Create { name: String },
    /// List prefixes
    List,
}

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
            proton,
            args,
        } => shortcut::add(
            &mut config,
            Shortcut {
                name,
                exe,
                prefix,
                game_id,
                proton,
                args,
            },
        ),
        Cli::Remove { name } => shortcut::remove(&mut config, &name),
        Cli::Prefix(PrefixCmd::Create { name }) => prefix::create(&name),
        Cli::Prefix(PrefixCmd::List) => {
            for name in prefix::list()? {
                println!("{name}");
            }
            Ok(())
        }
    }
}
