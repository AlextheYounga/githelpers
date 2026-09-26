use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const IDEA_TEMPLATE: &str = include_str!("../../templates/planning/01-idea.md");
const PLAN_TEMPLATE: &str = include_str!("../../templates/planning/02-plan.md");
const TASKS_TEMPLATE: &str = include_str!("../../templates/planning/03-tasks.md");

pub fn run() -> Result<(), String> {
    let branch = current_branch()?;
    let root = repository_root()?;
    let directory = root.join("docs/plans").join(&branch);

    fs::create_dir_all(&directory).map_err(|error| format!("create plan directory: {error}"))?;
    write_if_missing(&directory.join("01-idea.md"), IDEA_TEMPLATE)?;
    write_if_missing(&directory.join("02-plan.md"), PLAN_TEMPLATE)?;
    write_if_missing(&directory.join("03-tasks.md"), TASKS_TEMPLATE)?;

    println!("{}", directory.display());
    Ok(())
}

fn current_branch() -> Result<String, String> {
    let branch = git_output(
        ["rev-parse", "--abbrev-ref", "HEAD"],
        "determine the current branch",
    )?;
    if branch == "HEAD" {
        return Err("cannot create a plan from a detached HEAD".to_owned());
    }
    Ok(branch)
}

fn repository_root() -> Result<PathBuf, String> {
    Ok(PathBuf::from(git_output(
        ["rev-parse", "--show-toplevel"],
        "determine the repository root",
    )?))
}

fn git_output<const N: usize>(arguments: [&str; N], operation: &str) -> Result<String, String> {
    let output = Command::new("git")
        .args(arguments)
        .output()
        .map_err(|error| format!("{operation}: {error}"))?;
    if !output.status.success() {
        return Err(format!("{operation}: git command failed"));
    }

    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end_matches(&['\r', '\n'][..])
        .to_owned())
}

fn write_if_missing(path: &Path, contents: &str) -> Result<(), String> {
    if path.exists() {
        return Ok(());
    }
    fs::write(path, contents).map_err(|error| format!("write {}: {error}", path.display()))
}
