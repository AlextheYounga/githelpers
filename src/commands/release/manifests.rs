use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use serde_json::Value;
use toml_edit::{DocumentMut, value};

use super::{cargo, command};

struct Edit {
    path: PathBuf,
    content: String,
}

pub struct Plan {
    cargo: Vec<cargo::Workspace>,
    edits: Vec<Edit>,
    npm_locks: Vec<PathBuf>,
    pnpm_locks: Vec<PathBuf>,
    yarn_locks: Vec<PathBuf>,
    uv_locks: Vec<PathBuf>,
}

impl Plan {
    pub fn prepare(
        root: &Path,
        files: &[PathBuf],
        excluded: &HashSet<PathBuf>,
        version: &str,
        has_updater: bool,
    ) -> Result<Self, String> {
        for path in files {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if matches!(
                name,
                "Cargo.toml"
                    | "package.json"
                    | "pyproject.toml"
                    | "package-lock.json"
                    | "pnpm-lock.yaml"
                    | "yarn.lock"
                    | "uv.lock"
            ) && fs::symlink_metadata(root.join(path))
                .map_err(|e| format!("{}: {e}", path.display()))?
                .file_type()
                .is_symlink()
            {
                return Err(format!("refusing to update symlink: {}", path.display()));
            }
        }
        let mut recognized = HashSet::new();
        let cargo = cargo::prepare(root, files, excluded, version, &mut recognized)?;
        let mut edits = Vec::new();
        let mut npm_locks = Vec::new();
        let mut pnpm_locks = Vec::new();
        let mut yarn_locks = Vec::new();
        let mut uv_locks = Vec::new();
        for path in files {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            match name {
                "package.json" => {
                    let text = read(root, path)?;
                    let mut json: Value = serde_json::from_str(&text)
                        .map_err(|e| format!("{}: {e}", path.display()))?;
                    if let Some(current) = json.get_mut("version") {
                        if !current.is_string() {
                            return Err(format!("{}: version must be a string", path.display()));
                        }
                        recognized.insert(path.clone());
                        if !excluded.contains(path) && current.as_str() != Some(version) {
                            *current = Value::String(version.into());
                            let mut content =
                                serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?;
                            content.push('\n');
                            edits.push(Edit {
                                path: path.clone(),
                                content,
                            });
                        }
                    }
                }
                "pyproject.toml" => {
                    let text = read(root, path)?;
                    let mut doc = text
                        .parse::<DocumentMut>()
                        .map_err(|e| format!("{}: {e}", path.display()))?;
                    let project = doc.get("project");
                    let dynamic = project
                        .and_then(|p| p.get("dynamic"))
                        .and_then(|v| v.as_array())
                        .is_some_and(|a| a.iter().any(|v| v.as_str() == Some("version")));
                    if dynamic {
                        recognized.insert(path.clone());
                        if !excluded.contains(path) && !has_updater {
                            return Err(format!(
                                "{}: dynamic Python versions require a project-specific updater",
                                path.display()
                            ));
                        }
                        continue;
                    }
                    let has_project = project.and_then(|p| p.get("version")).is_some();
                    let has_poetry = doc
                        .get("tool")
                        .and_then(|t| t.get("poetry"))
                        .and_then(|p| p.get("version"))
                        .is_some();
                    if project.and_then(|p| p.get("name")).is_some() && !has_project && !has_poetry
                    {
                        recognized.insert(path.clone());
                        if !excluded.contains(path) && !has_updater {
                            return Err(format!(
                                "{}: no static Python version; provide --update-command",
                                path.display()
                            ));
                        }
                        continue;
                    }
                    if has_project || has_poetry {
                        let mut needs_update = false;
                        for target in [
                            has_project.then(|| &doc["project"]["version"]),
                            has_poetry.then(|| &doc["tool"]["poetry"]["version"]),
                        ]
                        .into_iter()
                        .flatten()
                        {
                            if !target.is_str() {
                                return Err(format!(
                                    "{}: version must be a string",
                                    path.display()
                                ));
                            }
                            needs_update |= target.as_str() != Some(version);
                        }
                        recognized.insert(path.clone());
                        if !excluded.contains(path) && needs_update {
                            if has_project {
                                replace_version(&mut doc["project"]["version"], version);
                            }
                            if has_poetry {
                                replace_version(&mut doc["tool"]["poetry"]["version"], version);
                            }
                            edits.push(Edit {
                                path: path.clone(),
                                content: doc.to_string(),
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        for path in excluded {
            if !recognized.contains(path) {
                return Err(format!(
                    "excluded path is not a supported package manifest: {}",
                    path.display()
                ));
            }
        }
        if !recognized.is_empty() && recognized.iter().all(|p| excluded.contains(p)) && !has_updater
        {
            return Err("all supported package manifests are excluded".into());
        }
        // An unchanged project can be released by tag without touching any
        // lockfiles or requiring their package managers.
        if !edits.is_empty() || !cargo.is_empty() || has_updater {
            for path in files {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                match name {
                    "package-lock.json" => {
                        npm_locks.push(path.parent().unwrap_or(Path::new("")).to_path_buf())
                    }
                    "pnpm-lock.yaml" => {
                        pnpm_locks.push(path.parent().unwrap_or(Path::new("")).to_path_buf())
                    }
                    "yarn.lock" => {
                        let directory = path.parent().unwrap_or(Path::new(""));
                        let contents = read(root, path)?;
                        let is_modern = contents.lines().any(|line| line == "__metadata:");
                        if is_modern {
                            if !has_updater {
                                return Err(format!(
                                    "{}: modern Yarn lockfiles require --update-command",
                                    path.display()
                                ));
                            }
                            continue;
                        }
                        let package_path = directory.join("package.json");
                        if root.join(&package_path).is_file() {
                            let package: Value = serde_json::from_str(&read(root, &package_path)?)
                                .map_err(|error| format!("{}: {error}", package_path.display()))?;
                            if package.get("workspaces").is_some() {
                                if !has_updater {
                                    return Err(format!(
                                        "{}: Yarn Classic workspaces require --update-command to avoid modifying workspace installations",
                                        path.display()
                                    ));
                                }
                                continue;
                            }
                        }
                        let yarn = match super::output(&root.join(directory), "yarn", ["--version"])
                        {
                            Ok(version) => version,
                            Err(_) if has_updater => continue,
                            Err(error) => return Err(error),
                        };
                        if !yarn.trim().starts_with("1.") {
                            if !has_updater {
                                return Err(format!(
                                    "{}: Yarn Classic is required; use --update-command for other Yarn versions",
                                    path.display()
                                ));
                            }
                            continue;
                        }
                        yarn_locks.push(directory.to_path_buf());
                    }
                    "uv.lock" => {
                        uv_locks.push(path.parent().unwrap_or(Path::new("")).to_path_buf())
                    }
                    "poetry.lock"
                    | "Pipfile.lock"
                    | "pdm.lock"
                    | "bun.lock"
                    | "bun.lockb"
                    | "npm-shrinkwrap.json"
                        if !has_updater =>
                    {
                        return Err(format!(
                            "unsupported lockfile {}; provide --update-command to update it",
                            path.display()
                        ));
                    }
                    _ => {}
                }
            }
        }
        if !npm_locks.is_empty() {
            super::output(root, "npm", ["--version"])?;
        }
        if !pnpm_locks.is_empty() {
            super::output(root, "pnpm", ["--version"])?;
        }
        if !uv_locks.is_empty() {
            super::output(root, "uv", ["--version"])?;
        }
        Ok(Self {
            cargo,
            edits,
            npm_locks,
            pnpm_locks,
            yarn_locks,
            uv_locks,
        })
    }

    pub fn apply_versions(&self, root: &Path, version: &str) -> Result<(), String> {
        for workspace in &self.cargo {
            workspace.update(root, version)?;
        }
        for edit in &self.edits {
            fs::write(root.join(&edit.path), &edit.content)
                .map_err(|e| format!("{}: {e}", edit.path.display()))?;
        }
        Ok(())
    }

    pub fn update_locks(&self, root: &Path) -> Result<(), String> {
        for directory in &self.npm_locks {
            command(
                &root.join(directory),
                "npm",
                [
                    "install",
                    "--package-lock-only",
                    "--ignore-scripts",
                    "--no-audit",
                    "--no-fund",
                ],
            )?;
        }
        for directory in &self.pnpm_locks {
            command(
                &root.join(directory),
                "pnpm",
                ["install", "--lockfile-only", "--ignore-scripts"],
            )?;
        }
        for directory in &self.yarn_locks {
            let modules = tempfile::tempdir().map_err(|error| {
                format!("cannot create temporary Yarn modules directory: {error}")
            })?;
            command(
                &root.join(directory),
                "yarn",
                [
                    std::ffi::OsStr::new("install"),
                    std::ffi::OsStr::new("--ignore-scripts"),
                    std::ffi::OsStr::new("--non-interactive"),
                    std::ffi::OsStr::new("--modules-folder"),
                    modules.path().as_os_str(),
                ],
            )?;
        }
        for directory in &self.uv_locks {
            command(&root.join(directory), "uv", ["lock"])?;
        }
        Ok(())
    }
}

fn replace_version(item: &mut toml_edit::Item, version: &str) {
    let decor = item.as_value().map(|v| v.decor().clone());
    *item = value(version);
    if let (Some(decor), Some(value)) = (decor, item.as_value_mut()) {
        *value.decor_mut() = decor;
    }
}

fn read(root: &Path, path: &Path) -> Result<String, String> {
    fs::read_to_string(root.join(path)).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn pnpm_release_updates_package_version_and_regenerates_lockfile() {
        if super::super::output(Path::new("."), "pnpm", ["--version"]).is_err() {
            eprintln!("skipping pnpm test: pnpm is unavailable");
            return;
        }
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("githelpers-pnpm-{unique}"));
        fs::create_dir_all(root.join("dependency")).expect("create fixture");
        fs::write(
            root.join("package.json"),
            r#"{"name":"example","version":"0.1.4","dependencies":{"dependency":"file:dependency"}}"#,
        )
        .expect("write package");
        fs::write(
            root.join("dependency/package.json"),
            r#"{"name":"dependency","version":"1.0.0"}"#,
        )
        .expect("write dependency");
        fs::write(root.join("pnpm-lock.yaml"), "lockfileVersion: '9.0'\n").expect("write lockfile");

        let files = vec!["package.json".into(), "pnpm-lock.yaml".into()];
        let plan = Plan::prepare(&root, &files, &HashSet::new(), "0.1.5", false)
            .expect("pnpm lockfile should be supported");
        plan.apply_versions(&root, "0.1.5").expect("update version");
        plan.update_locks(&root).expect("regenerate lockfile");

        let package: Value =
            serde_json::from_str(&fs::read_to_string(root.join("package.json")).unwrap()).unwrap();
        assert_eq!(package["version"], "0.1.5");
        let lock = fs::read_to_string(root.join("pnpm-lock.yaml")).expect("read lockfile");
        assert!(lock.contains("file:dependency"), "{lock}");
        fs::remove_dir_all(root).expect("remove fixture");
    }
}
