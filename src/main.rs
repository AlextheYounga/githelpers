mod commands;
mod tmux;

use commands::{countlines, delete_merged, mega_prune, pull_all_branches, worktree};

use std::{
    io::{self, IsTerminal},
    process::ExitCode,
};

use clap::{Parser, Subcommand};
use inquire::Select;

#[derive(Parser)]
#[command(version, about = "Useful commands for Git repositories")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Count lines last attributed to each author in HEAD.
    Countlines,
    /// List merged local branches, or delete them with --delete.
    DeleteMerged {
        /// Delete the listed branches.
        #[arg(long)]
        delete: bool,
    },
    /// Fetch all remotes, create local tracking branches for origin, and pull.
    PullAllBranches,
    /// Expire reflogs and prune all unreachable objects immediately.
    MegaPrune,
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
        Commands::Countlines => countlines::run(),
        Commands::DeleteMerged { delete } => delete_merged::run(delete),
        Commands::PullAllBranches => pull_all_branches::run(),
        Commands::MegaPrune => mega_prune::run(),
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
