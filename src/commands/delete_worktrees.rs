use std::{path::PathBuf, process::Command};

use super::worktree;

pub fn run() -> Result<(), String> {
    let current_worktree = current_worktree_path()?;
    let worktrees = worktree::list()?;
    let mut removed = 0;

    for candidate in worktrees {
        if candidate.path == current_worktree {
            continue;
        }

        let status = Command::new("git")
            .args(["worktree", "remove", "--force", "--"])
            .arg(&candidate.path)
            .status()
            .map_err(|error| format!("remove worktree {}: {error}", candidate.path.display()))?;

        if !status.success() {
            return Err(format!(
                "remove worktree {}: git worktree remove failed",
                candidate.path.display()
            ));
        }

        println!("removed worktree: {}", candidate.path.display());
        removed += 1;
    }

    if removed == 0 {
        println!("no linked worktrees to remove");
    }

    Ok(())
}

fn current_worktree_path() -> Result<PathBuf, String> {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .map_err(|error| format!("find current Git worktree: {error}"))?;

    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if error.is_empty() {
            "not in a Git repository".to_owned()
        } else {
            format!("find current Git worktree: {error}")
        });
    }

    let path = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if path.is_empty() {
        return Err("find current Git worktree: Git returned an empty path".to_owned());
    }

    Ok(path.into())
}
