use std::{
    io::{self, Write},
    path::Path,
    process::Command,
};

pub fn run(path: &Path) -> Result<(), String> {
    let output = Command::new("git")
        .args([
            "log",
            "--diff-filter=A",
            "--follow",
            "--format=%H %ad",
            "--",
        ])
        .arg(path)
        .output()
        .map_err(|error| format!("find file creation: {error}"))?;

    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if error.is_empty() {
            "find file creation: git command failed".to_owned()
        } else {
            format!("find file creation: {error}")
        });
    }

    io::stdout()
        .write_all(&output.stdout)
        .map_err(|error| format!("write file creation: {error}"))
}
