use std::{
    cmp::Reverse,
    collections::BTreeSet,
    ffi::OsString,
    fs,
    io::{self, Write},
    os::unix::ffi::OsStringExt,
    path::{Component, Path, PathBuf},
    process::Command,
};

pub fn run() -> Result<(), String> {
    let root = repository_root()?;
    let status = git_output(
        &root,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
        "inspect changes",
    )?;
    let files = deletion_candidates(&root)?;

    if status.is_empty() && files.is_empty() {
        println!("no changes to discard");
        return Ok(());
    }

    let summary = git_output(
        &root,
        &["status", "--short", "--untracked-files=all"],
        "show changes",
    )?;
    println!("Changes throughout the repository (tracked changes will be restored):");
    print!("{}", String::from_utf8_lossy(&summary));
    println!("\nFiles to delete (empty parent directories may also be removed):");
    if files.is_empty() {
        println!("  (none)");
    }
    for file in &files {
        println!("  {:?}", file);
    }
    print!("\nDiscard these changes and delete these files? [y/N] ");
    io::stdout()
        .flush()
        .map_err(|error| format!("display confirmation: {error}"))?;
    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(|error| format!("read confirmation: {error}"))?;
    if !matches!(answer.trim(), "y" | "Y" | "yes" | "YES") {
        println!("discard cancelled; no changes made");
        return Ok(());
    }

    if git_output(
        &root,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
        "recheck changes",
    )? != status
        || deletion_candidates(&root)? != files
    {
        return Err(
            "repository changed while awaiting confirmation; nothing discarded, please retry"
                .to_owned(),
        );
    }
    run_git(&root, ["reset"], "unstage changes")?;
    if !git_output(&root, &["ls-files", "-z"], "list tracked files")?.is_empty() {
        run_git(&root, ["restore", "."], "restore tracked files")?;
    }
    delete_untracked_files(&root, &files)
}

fn delete_untracked_files(root: &Path, files: &[PathBuf]) -> Result<(), String> {
    if files.is_empty() {
        println!("no untracked files to delete");
        return Ok(());
    }

    let mut emptied_directories = BTreeSet::new();

    for file in files {
        let path = root.join(file);

        if is_directory(&path) {
            println!("kept directory: {:?}", file);
            continue;
        }

        for parent in file
            .ancestors()
            .skip(1)
            .take_while(|p| !p.as_os_str().is_empty())
        {
            let metadata = fs::symlink_metadata(root.join(parent))
                .map_err(|error| format!("check parent {}: {error}", parent.display()))?;
            if !metadata.is_dir() {
                return Err(format!(
                    "refusing to follow non-directory parent: {}",
                    parent.display()
                ));
            }
        }
        if !path.exists()
            && fs::symlink_metadata(&path).is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
        {
            continue;
        }
        fs::remove_file(&path).map_err(|error| format!("delete {}: {error}", file.display()))?;
        println!("deleted: {}", file.display());
        record_emptied_directories(file, &mut emptied_directories);
    }

    remove_emptied_directories(root, emptied_directories);
    Ok(())
}

fn deletion_candidates(root: &Path) -> Result<Vec<PathBuf>, String> {
    let untracked = git_output(
        root,
        &["ls-files", "--others", "--exclude-standard", "-z"],
        "list untracked files",
    )?;
    let added = git_output(
        root,
        &[
            "diff",
            "--cached",
            "--no-renames",
            "--diff-filter=A",
            "--name-only",
            "-z",
        ],
        "list staged new files",
    )?;
    let mut files = BTreeSet::new();
    for entry in untracked
        .split(|b| *b == 0)
        .chain(added.split(|b| *b == 0))
        .filter(|entry| !entry.is_empty())
    {
        let path = validate(entry)?;
        match fs::symlink_metadata(root.join(&path)) {
            Ok(metadata) if !metadata.is_dir() => {
                files.insert(path);
            }
            Ok(_) => println!("keeping directory or nested repository: {:?}", path),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("inspect {}: {error}", path.display())),
        }
    }
    Ok(files.into_iter().collect())
}

fn validate(entry: &[u8]) -> Result<PathBuf, String> {
    let file = PathBuf::from(OsString::from_vec(entry.to_owned()));

    let regular = file
        .components()
        .all(|component| matches!(component, Component::Normal(_)));

    if regular {
        Ok(file)
    } else {
        Err(format!("unexpected path from Git: {}", file.display()))
    }
}

fn record_emptied_directories(file: &Path, emptied_directories: &mut BTreeSet<PathBuf>) {
    let mut directory = file.parent();

    while let Some(current) = directory {
        if current.as_os_str().is_empty() {
            return;
        }

        emptied_directories.insert(current.to_owned());
        directory = current.parent();
    }
}

fn remove_emptied_directories(root: &Path, emptied_directories: BTreeSet<PathBuf>) {
    let mut directories: Vec<PathBuf> = emptied_directories.into_iter().collect();
    directories.sort_by_key(|directory| Reverse(directory.components().count()));

    for directory in directories {
        if fs::remove_dir(root.join(&directory)).is_ok() {
            println!("removed empty directory: {}", directory.display());
        }
    }
}

fn is_directory(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|metadata| metadata.is_dir())
        .unwrap_or(false)
}

fn repository_root() -> Result<PathBuf, String> {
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

    let mut path = output.stdout;
    if path.last() == Some(&b'\n') {
        path.pop();
    }
    if path.is_empty() {
        return Err("find current Git worktree: Git returned an empty path".to_owned());
    }

    Ok(PathBuf::from(OsString::from_vec(path)))
}

fn git_output(root: &Path, args: &[&str], operation: &str) -> Result<Vec<u8>, String> {
    let output = Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .map_err(|error| format!("{operation}: {error}"))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(git_failure(operation, &output.stderr))
    }
}

fn run_git<const N: usize>(
    root: &Path,
    arguments: [&str; N],
    operation: &str,
) -> Result<(), String> {
    let output = Command::new("git")
        .current_dir(root)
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
