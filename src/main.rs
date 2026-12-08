mod config;
mod prefix;
mod runner;
mod shortcut;

use std::process::ExitCode;

use clap::Parser;
use runner::Runner;

#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    /// Prefix to use.
    #[arg(short, long)]
    prefix: String,

    /// Shortcut to run.
    #[arg(short, long)]
    shortcut: String,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    let runner = Runner {
        prefix: cli.prefix,
        shortcut: cli.shortcut,
    };

    match runner.run() {
        Ok(status) if status.success() => ExitCode::SUCCESS,
        Ok(status) => {
            eprintln!("umu-run exited with {status}");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
