mod commands;
mod tmux;

use commands::{
    authors, bundle, discard, file_created, latest, loc, merged, prune, release, sync, worktree,
};

use std::{
    io::{self, IsTerminal},
    path::PathBuf,
    process::ExitCode,
};

use clap::{CommandFactory, Parser, Subcommand};
use inquire::Select;

#[derive(Parser)]
#[command(version, about = "Useful commands for Git repositories")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Inspect relationships between local branches.
    Branch {
        #[command(subcommand)]
        action: BranchAction,
    },
    /// Select a worktree and open it in a tmux window.
    Worktree {
        #[command(subcommand)]
        action: Option<WorktreeAction>,
    },
    /// List merged local branches.
    Merged {
        #[command(subcommand)]
        action: Option<MergedAction>,
    },
    /// Fetch all remotes, create local tracking branches for origin, and pull.
    Sync,
    /// Show commits across all refs in date order.
    Latest,
    /// Show the commit that created a file, following renames.
    FileCreated {
        /// File whose creation commit to show.
        #[arg(value_name = "PATH")]
        path: PathBuf,
    },
    /// Count lines last attributed to each author in HEAD.
    Authors,
    /// Count lines in tracked regular files.
    Loc,
    /// Discard every change: restore tracked files and delete untracked ones.
    Discard,
    /// Expire reflogs and prune all unreachable objects immediately.
    Prune,
    /// Bundle all Git refs into a file named after the repository.
    Bundle {
        /// Repository directory (defaults to the current directory).
        #[arg(value_name = "PATH", default_value = ".")]
        path: PathBuf,
    },
    /// Update workspace versions and finish a Git Flow release.
    Release {
        /// Explicit release version (unless a version bump flag is given).
        #[arg(required_unless_present_any = ["patch", "minor", "major"], conflicts_with_all = ["patch", "minor", "major"])]
        version: Option<String>,
        /// Increment the patch version.
        #[arg(long, conflicts_with_all = ["minor", "major"])]
        patch: bool,
        /// Increment the minor version and reset the patch version.
        #[arg(long, conflicts_with = "major")]
        minor: bool,
        /// Increment the major version and reset the minor and patch versions.
        #[arg(long)]
        major: bool,
        /// Repository-relative manifest path to leave unchanged (repeatable).
        #[arg(long, value_name = "PATH")]
        exclude: Vec<PathBuf>,
        /// Run an additional project-specific updater with the version as its argument.
        #[arg(long, value_name = "PATH")]
        update_command: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum BranchAction {
    /// Show where local branches share history with a base branch.
    Lifespan {
        /// Branch or commit to compare against (defaults to HEAD).
        #[arg(value_name = "BASE", default_value = "HEAD")]
        base: String,
    },
}

#[derive(Subcommand)]
enum WorktreeAction {
    /// Remove all linked worktrees except the current checkout.
    Clean,
}

#[derive(Subcommand)]
enum MergedAction {
    /// Delete the listed merged branches.
    Clean,
}

fn main() -> ExitCode {
    if std::env::args_os().len() == 1 {
        return match Cli::command().print_help() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        };
    }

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
        Some(Commands::Branch {
            action: BranchAction::Lifespan { base },
        }) => commands::branch::lifespan(&base),
        None | Some(Commands::Worktree { action: None }) => select_worktree(),
        Some(Commands::Worktree {
            action: Some(WorktreeAction::Clean),
        }) => worktree::clean(),
        Some(Commands::Merged { action: None }) => merged::run(),
        Some(Commands::Merged {
            action: Some(MergedAction::Clean),
        }) => merged::clean(),
        Some(Commands::Sync) => sync::run(),
        Some(Commands::Latest) => latest::run(),
        Some(Commands::FileCreated { path }) => file_created::run(&path),
        Some(Commands::Authors) => authors::run(),
        Some(Commands::Loc) => loc::run(),
        Some(Commands::Discard) => discard::run(),
        Some(Commands::Prune) => prune::run(),
        Some(Commands::Bundle { path }) => bundle::run(&path),
        Some(Commands::Release {
            version,
            patch,
            minor,
            major,
            exclude,
            update_command,
        }) => {
            let selection = match (version, patch, minor, major) {
                (Some(version), false, false, false) => {
                    release::VersionSelection::Explicit(version)
                }
                (None, true, false, false) => release::VersionSelection::Patch,
                (None, false, true, false) => release::VersionSelection::Minor,
                (None, false, false, true) => release::VersionSelection::Major,
                _ => return Err("choose exactly one release version or version flag".into()),
            };
            release::run(selection, &exclude, update_command.as_deref())
        }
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
