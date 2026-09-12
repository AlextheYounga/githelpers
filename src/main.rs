mod tmux;
mod commands;

use commands::worktree;

use std::{
    io::{self, IsTerminal},
    process::ExitCode,
};

use clap::{Parser, Subcommand};
use inquire::Select;

#[derive(Parser)]
#[command(version, about = "Navigate between Git worktrees")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Select a worktree and open it in a tmux window.
    Worktree,
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.command {
        Commands::Worktree => select_worktree(),
    }
}

fn select_worktree() -> Result<(), String> {
    let worktrees = worktree::list()?;
    if worktrees.is_empty() {
        return Err("no selectable worktrees found in the current repository".to_owned());
    }
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("interactive worktree selection requires a terminal".to_owned());
    }

    let selected = Select::new("Select worktree:", worktrees)
        .prompt()
        .map_err(|error| format!("worktree selection cancelled: {error}"))?;

    tmux::open_worktree(&selected)
}
