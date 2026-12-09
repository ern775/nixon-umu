mod config;
mod prefix;
mod runner;
mod shortcut;

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::{Parser, Subcommand};

use config::Config;
use shortcut::Shortcut;

#[derive(Parser)]
#[command(version, about)]
enum Cli {
    /// Run a shortcut
    Run {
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
    Remove { name: String },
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
    if let Err(e) = run(Cli::parse()) {
        eprintln!("error: {e:#}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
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
