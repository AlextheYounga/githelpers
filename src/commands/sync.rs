use std::process::Command;

pub fn run() -> Result<(), String> {
    run_git(["fetch", "--all"], "fetch all remotes")?;

    for branch in origin_branches()? {
        if !local_branch_exists(&branch)? {
            let remote_branch = format!("origin/{branch}");
            run_git(
                ["branch", "--track", &branch, &remote_branch],
                "create tracking branch",
            )?;
        }
    }

    run_git(["pull", "--all"], "pull all remotes")
}

fn origin_branches() -> Result<Vec<String>, String> {
    let output = Command::new("git")
        .args([
            "for-each-ref",
            "--format=%(refname:strip=3)",
            "refs/remotes/origin",
        ])
        .output()
        .map_err(|error| format!("list origin branches: {error}"))?;

    if !output.status.success() {
        return Err(git_failure("list origin branches", &output.stderr));
    }

    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|branch| *branch != "HEAD")
        .map(str::to_owned)
        .collect())
}

fn local_branch_exists(branch: &str) -> Result<bool, String> {
    let reference = format!("refs/heads/{branch}");
    let status = Command::new("git")
        .args(["show-ref", "--verify", "--quiet", &reference])
        .status()
        .map_err(|error| format!("check local branch '{branch}': {error}"))?;

    match status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => Err(format!("check local branch '{branch}': git command failed")),
    }
}

fn run_git<const N: usize>(arguments: [&str; N], operation: &str) -> Result<(), String> {
    let output = Command::new("git")
        .args(arguments)
        .output()
        .map_err(|error| format!("{operation}: {error}"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(git_failure(operation, &output.stderr))
    }
}

fn git_failure(operation: &str, stderr: &[u8]) -> String {
    let error = String::from_utf8_lossy(stderr).trim().to_owned();
    if error.is_empty() {
        format!("{operation}: git command failed")
    } else {
        format!("{operation}: {error}")
    }
}
