use std::{
    fs::{self, OpenOptions},
    path::Path,
    process::{Command, Stdio},
};

pub fn run(repository: &Path) -> Result<(), String> {
    let root = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .current_dir(repository)
        .output()
        .map_err(|error| format!("find repository root: {error}"))?;
    if !root.status.success() {
        return Err(format!(
            "find repository root: {}",
            String::from_utf8_lossy(&root.stderr).trim()
        ));
    }
    let root = std::str::from_utf8(&root.stdout)
        .map_err(|_| "repository path is not valid UTF-8".to_owned())?
        .strip_suffix('\n')
        .ok_or("git returned an invalid repository path")?;
    let name = Path::new(root)
        .file_name()
        .ok_or("repository root has no directory name")?;
    let mut filename = name.to_os_string();
    filename.push(".bundle");
    let path = Path::new(&filename);
    let fetch = Command::new("git")
        .arg("fetch")
        .current_dir(repository)
        .status()
        .map_err(|error| format!("run git fetch: {error}"))?;
    if !fetch.success() {
        return Err(format!(
            "git fetch failed with {fetch}; bundle was not created"
        ));
    }
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| format!("create {}: {error}", path.display()))?;

    let result = Command::new("git")
        .args(["bundle", "create", "-", "--all"])
        .current_dir(repository)
        .stdout(Stdio::from(file))
        .status();
    match result {
        Ok(status) if status.success() => {
            println!("Created {}", path.display());
            Ok(())
        }
        result => {
            if let Err(error) = fs::remove_file(path) {
                return Err(format!(
                    "bundle creation failed; could not remove incomplete {}: {error}",
                    path.display()
                ));
            }
            match result {
                Ok(status) => Err(format!("git bundle failed with {status}")),
                Err(error) => Err(format!("run git bundle: {error}")),
            }
        }
    }
}
