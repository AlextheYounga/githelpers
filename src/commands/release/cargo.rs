use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use serde_json::Value;

use super::{command, output};

pub struct Workspace {
    manifest: PathBuf,
    excluded_names: Vec<String>,
}

impl Workspace {
    fn args(&self, version: &str, dry_run: bool) -> Vec<String> {
        let mut args = vec![
            "set-version".into(),
            version.into(),
            "--workspace".into(),
            "--manifest-path".into(),
            self.manifest.to_string_lossy().into_owned(),
        ];
        for name in &self.excluded_names {
            args.extend(["--exclude".into(), name.clone()]);
        }
        if dry_run {
            args.push("--dry-run".into());
        }
        args
    }

    pub fn update(&self, root: &Path, version: &str) -> Result<(), String> {
        command(root, "cargo", self.args(version, false))
    }
}

pub fn prepare(
    root: &Path,
    files: &[PathBuf],
    excluded: &HashSet<PathBuf>,
    version: &str,
    recognized: &mut HashSet<PathBuf>,
) -> Result<Vec<Workspace>, String> {
    let manifests = files
        .iter()
        .filter(|p| p.file_name().is_some_and(|n| n == "Cargo.toml"));
    let mut workspaces: HashMap<PathBuf, Workspace> = HashMap::new();
    for path in manifests {
        if recognized.contains(path) {
            continue;
        }
        let absolute = root.join(path);
        let metadata = output(
            root,
            "cargo",
            [
                "metadata",
                "--no-deps",
                "--locked",
                "--format-version",
                "1",
                "--manifest-path",
                absolute.to_str().ok_or("non-UTF-8 Cargo manifest path")?,
            ],
        )?;
        let metadata: Value =
            serde_json::from_str(&metadata).map_err(|e| format!("invalid cargo metadata: {e}"))?;
        let workspace_root = PathBuf::from(
            metadata["workspace_root"]
                .as_str()
                .ok_or("missing Cargo workspace root")?,
        );
        if !workspace_root.starts_with(root) {
            return Err(format!(
                "Cargo workspace is outside the repository: {}",
                workspace_root.display()
            ));
        }
        if workspaces.contains_key(&workspace_root) {
            continue;
        }
        let members = metadata["workspace_members"]
            .as_array()
            .ok_or("missing Cargo workspace members")?;
        let packages = metadata["packages"]
            .as_array()
            .ok_or("missing Cargo packages")?;
        let mut names = Vec::new();
        let mut member_count = 0;
        for package in packages {
            if !members.contains(&package["id"]) {
                continue;
            }
            member_count += 1;
            let manifest = Path::new(
                package["manifest_path"]
                    .as_str()
                    .ok_or("missing Cargo manifest path")?,
            );
            let relative = manifest
                .strip_prefix(root)
                .map_err(|_| "Cargo package is outside the repository")?
                .to_path_buf();
            if !files.contains(&relative) {
                return Err(format!(
                    "Cargo workspace manifest is not tracked: {}",
                    relative.display()
                ));
            }
            recognized.insert(relative.clone());
            if excluded.contains(&relative) {
                let text = std::fs::read_to_string(manifest)
                    .map_err(|e| format!("{}: {e}", manifest.display()))?;
                let doc = text
                    .parse::<toml_edit::DocumentMut>()
                    .map_err(|e| format!("{}: {e}", manifest.display()))?;
                if doc
                    .get("package")
                    .and_then(|p| p.get("version"))
                    .and_then(|v| v.get("workspace"))
                    .and_then(|v| v.as_bool())
                    == Some(true)
                {
                    return Err(format!(
                        "excluded Cargo package {} inherits its workspace version",
                        relative.display()
                    ));
                }
                names.push(
                    package["name"]
                        .as_str()
                        .ok_or("missing Cargo package name")?
                        .to_owned(),
                );
            }
        }
        if names.len() == member_count {
            continue;
        }
        let workspace = Workspace {
            manifest: workspace_root.join("Cargo.toml"),
            excluded_names: names,
        };
        output(root, "cargo", workspace.args(version, true))?;
        workspaces.insert(workspace_root, workspace);
    }
    let mut workspaces: Vec<_> = workspaces.into_values().collect();
    workspaces.sort_by(|a, b| a.manifest.cmp(&b.manifest));
    Ok(workspaces)
}
