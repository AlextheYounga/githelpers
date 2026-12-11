use std::process::Command;

pub fn run() -> Result<(), String> {
    let branches = merged_branches()?;

    if branches.is_empty() {
        println!("No merged branches to delete.");
        return Ok(());
    }

    for branch in &branches {
        println!("{branch}");
    }

    eprintln!("Run again with 'githelpers merged clean' to delete these branches.");
    Ok(())
}

pub fn clean() -> Result<(), String> {
    let branches = merged_branches()?;

    if branches.is_empty() {
        println!("No merged branches to delete.");
        return Ok(());
    }

    for branch in branches {
        println!("{branch}");
        run_git(["branch", "-d", &branch], "delete merged branch")?;
    }

    Ok(())
}

fn merged_branches() -> Result<Vec<String>, String> {
    let output = Command::new("git")
        .args([
            "for-each-ref",
            "--merged=HEAD",
            "--format=%(refname:short)",
            "refs/heads",
        ])
        .output()
        .map_err(|error| format!("list merged branches: {error}"))?;

    if !output.status.success() {
        return Err(git_failure("list merged branches", &output.stderr));
    }

    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|branch| *branch != "main" && *branch != "master")
        .map(str::to_owned)
        .collect())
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
