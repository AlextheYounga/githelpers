use std::process::Command;

pub fn run() -> Result<(), String> {
    let status = Command::new("git")
        .args([
            "-c",
            "gc.reflogExpire=0",
            "-c",
            "gc.reflogExpireUnreachable=0",
            "-c",
            "gc.rerereresolved=0",
            "-c",
            "gc.rerereunresolved=0",
            "-c",
            "gc.pruneExpire=now",
            "gc",
        ])
        .status()
        .map_err(|error| format!("prune Git repository: {error}"))?;

    if status.success() {
        Ok(())
    } else {
        Err("prune Git repository: git gc failed".to_owned())
    }
}
