use std::{collections::BTreeMap, process::Command};

pub fn run() -> Result<(), String> {
    let files = git_output(
        ["ls-tree", "-r", "-z", "--name-only", "HEAD"],
        "list files in HEAD",
    )?;
    let mut line_counts = BTreeMap::new();

    for file in files.split('\0').filter(|file| !file.is_empty()) {
        let blame = git_output(
            ["blame", "--line-porcelain", "HEAD", "--", file],
            "blame file",
        )?;
        for line in blame.lines() {
            if let Some(author) = line.strip_prefix("author ") {
                *line_counts.entry(author.to_owned()).or_insert(0_u64) += 1;
            }
        }
    }

    for (author, line_count) in line_counts {
        println!("{author} {line_count}");
    }

    Ok(())
}

fn git_output<const N: usize>(arguments: [&str; N], operation: &str) -> Result<String, String> {
    let output = Command::new("git")
        .args(arguments)
        .output()
        .map_err(|error| format!("{operation}: {error}"))?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let error = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        Err(if error.is_empty() {
            format!("{operation}: git command failed")
        } else {
            format!("{operation}: {error}")
        })
    }
}
