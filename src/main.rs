mod commands;
mod tmux;

use commands::{
    countlines, delete_merged, delete_worktrees, file_created, loc, mega_prune, pull_all_branches,
    worktree,
};

use std::{
    io::{self, IsTerminal},
    path::PathBuf,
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
    /// Remove all linked worktrees except the current checkout.
    DeleteWorktrees,
    /// Show the commit that created a file, following renames.
    FileCreated {
        /// File whose creation commit to show.
        #[arg(value_name = "PATH")]
        path: PathBuf,
    },
    /// Count lines in tracked regular files.
    Loc,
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
        Commands::DeleteWorktrees => delete_worktrees::run(),
        Commands::FileCreated { path } => file_created::run(&path),
        Commands::Loc => loc::run(),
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

    println!("branch: {}", selected.branch_name());
    println!("worktree: {}", selected.path.display());
    tmux::open_worktree(&selected)
}
