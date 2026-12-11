use std::process::Command;

pub fn run() -> Result<(), String> {
    let status = Command::new("git")
        .args(["log", "--date-order", "--all"])
        .status()
        .map_err(|error| format!("show latest commits: {error}"))?;

    if status.success() {
        Ok(())
    } else {
        Err("show latest commits: git log failed".to_owned())
    }
}
