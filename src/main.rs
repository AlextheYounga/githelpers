mod worktree;

use std::{
    env, fs,
    io::{self, IsTerminal},
    path::Path,
    process::ExitCode,
};

use clap::{Parser, Subcommand};
use inquire::Select;

const NAVIGATION_MARKER: &str = "GITHELPERS_CD=";

#[derive(Parser)]
#[command(version, about = "Navigate between Git worktrees")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Select an existing worktree and emit its directory for shell navigation.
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

    emit_navigation_marker(&selected.path)
}

fn emit_navigation_marker(path: &Path) -> Result<(), String> {
    let path = path
        .to_str()
        .ok_or_else(|| "selected worktree path is not valid UTF-8".to_owned())?;

    println!("{NAVIGATION_MARKER}{path}");

    if let Some(marker_file) = env::var_os("GITHELPERS_CD_FILE") {
        write_navigation_marker(Path::new(&marker_file), path)?;
    }

    Ok(())
}

fn write_navigation_marker(marker_file: &Path, path: &str) -> Result<(), String> {
    fs::write(marker_file, path).map_err(|error| format!("write navigation marker: {error}"))
}

#[cfg(test)]
mod tests {
    use std::{env, fs};

    use super::write_navigation_marker;

    #[test]
    fn navigation_marker_is_written_for_shell_integration() {
        let marker_file = env::temp_dir().join(format!("githelpers-test-{}", std::process::id()));

        write_navigation_marker(&marker_file, "/repo/.worktrees/feature")
            .expect("marker should be written");

        assert_eq!(
            fs::read_to_string(&marker_file).expect("marker file should exist"),
            "/repo/.worktrees/feature"
        );
        fs::remove_file(&marker_file).expect("marker file should be removed");
    }
}
