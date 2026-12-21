mod cargo;
mod history;
mod manifests;
mod version;

use std::{
    collections::HashSet,
    ffi::OsStr,
    path::{Component, Path, PathBuf},
    process::Command,
};

pub enum VersionSelection {
    Explicit(String),
    Patch,
    Minor,
    Major,
}

pub fn run(
    selection: VersionSelection,
    exclusions: &[PathBuf],
    updater: Option<&Path>,
) -> Result<(), String> {
    if let VersionSelection::Explicit(version) = &selection {
        semver::Version::parse(version).map_err(|e| format!("invalid release version: {e}"))?;
    }
    let root = output(Path::new("."), "git", ["rev-parse", "--show-toplevel"])?
        .strip_suffix('\n')
        .ok_or("git did not return a repository root")?
        .to_owned();
    let root = Path::new(&root);
    if !output(
        root,
        "git",
        ["status", "--porcelain", "--untracked-files=all"],
    )?
    .is_empty()
    {
        return Err("the working tree must be clean before starting a release".into());
    }
    let original_head = output(root, "git", ["rev-parse", "HEAD"])?;
    let files = output(root, "git", ["ls-files", "-z"])?;
    let files: Vec<PathBuf> = files
        .split('\0')
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .collect();
    let excluded = exclusions
        .iter()
        .map(|path| {
            if path.as_os_str().is_empty()
                || path
                    .components()
                    .any(|c| !matches!(c, Component::Normal(_)))
            {
                return Err(format!(
                    "exclude must be a repository-relative file path: {}",
                    path.display()
                ));
            }
            if !files.contains(path) {
                return Err(format!("excluded file is not tracked: {}", path.display()));
            }
            Ok(path.clone())
        })
        .collect::<Result<HashSet<_>, _>>()?;
    let version = match selection {
        VersionSelection::Explicit(version) => version,
        selection => version::infer(root, &files, &excluded, selection)?,
    };
    let version = version.as_str();
    let finish_help = output(root, "git", ["flow", "release", "finish", "--help"])?;
    if !finish_help.contains("--no-push")
        || !finish_help.contains("--no-pushtag")
        || !finish_help.contains("--keepremote")
        || !finish_help.contains("--no-fetch")
    {
        return Err(
            "git flow must support --no-push, --no-pushtag, --keepremote and --no-fetch for safe release finishing".into(),
        );
    }
    if let Some(path) = updater
        && !root.join(path).is_file()
    {
        return Err(format!("update command not found: {}", path.display()));
    }
    let plan = manifests::Plan::prepare(root, &files, &excluded, version, updater.is_some())?;
    if !output(
        root,
        "git",
        ["status", "--porcelain", "--untracked-files=all"],
    )?
    .is_empty()
    {
        return Err("preflight changed the working tree; inspect it before retrying".into());
    }
    command(
        root,
        "git",
        [
            "flow",
            "release",
            "start",
            version,
            "--no-fetch",
            "--no-worktree",
        ],
    )
    .map_err(|error| {
        format!("{error}\nRelease start may have changed Git state; inspect it before retrying.")
    })?;
    let result = (|| {
        if output(root, "git", ["rev-parse", "HEAD"])? != original_head {
            return Err("release was started from a different commit than the checked-out version; no version updates were applied".into());
        }
        if !output(
            root,
            "git",
            ["status", "--porcelain", "--untracked-files=all"],
        )?
        .is_empty()
        {
            return Err(
                "working tree changed while starting the release; no version updates were applied"
                    .into(),
            );
        }
        plan.apply_versions(root, version)?;
        if let Some(path) = updater {
            command(root, root.join(path), [OsStr::new(version)])?;
        }
        plan.update_locks(root)?;
        if !output(
            root,
            "git",
            ["status", "--porcelain", "--untracked-files=all"],
        )?
        .is_empty()
        {
            command(root, "git", ["add", "--all"])?;
            command(
                root,
                "git",
                ["commit", "-m", &format!("build: bump version to {version}")],
            )?;
        }
        command(
            root,
            "git",
            [
                "flow",
                "release",
                "finish",
                version,
                "--message",
                &format!("Release {version}"),
                "--no-push",
                "--no-pushtag",
                "--keepremote",
                "--no-fetch",
            ],
        )?;
        Ok(())
    })();
    result.map_err(|error: String| format!("{error}\nRelease may be partially completed; inspect Git status and release branches before continuing. No rollback was attempted."))
}

fn output<I, S>(root: &Path, program: impl AsRef<OsStr>, args: I) -> Result<String, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let result = Command::new(&program)
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|e| format!("could not run {}: {e}", program.as_ref().to_string_lossy()))?;
    if !result.status.success() {
        return Err(format!(
            "{} failed: {}",
            program.as_ref().to_string_lossy(),
            String::from_utf8_lossy(&result.stderr).trim()
        ));
    }
    String::from_utf8(result.stdout).map_err(|_| {
        format!(
            "{} returned non-UTF-8 output",
            program.as_ref().to_string_lossy()
        )
    })
}

fn command<I, S>(root: &Path, program: impl AsRef<OsStr>, args: I) -> Result<(), String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let status = Command::new(&program)
        .args(args)
        .current_dir(root)
        .status()
        .map_err(|e| format!("could not run {}: {e}", program.as_ref().to_string_lossy()))?;
    if !status.success() {
        return Err(format!(
            "{} failed with {status}",
            program.as_ref().to_string_lossy()
        ));
    }
    Ok(())
}
