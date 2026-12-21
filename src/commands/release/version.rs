use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use semver::Version;
use serde_json::Value;
use toml_edit::DocumentMut;

use super::{VersionSelection, output};

pub fn infer(
    root: &Path,
    files: &[PathBuf],
    excluded: &HashSet<PathBuf>,
    selection: VersionSelection,
) -> Result<String, String> {
    let mut current: Option<(Version, &Path)> = None;
    let mut unavailable: Option<(&Path, &str)> = None;
    for path in files.iter().filter(|path| !excluded.contains(*path)) {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if !matches!(name, "Cargo.toml" | "package.json" | "pyproject.toml") {
            continue;
        }
        let absolute = root.join(path);
        if fs::symlink_metadata(&absolute)
            .map_err(|e| format!("{}: {e}", path.display()))?
            .file_type()
            .is_symlink()
        {
            return Err(format!("refusing to read symlink: {}", path.display()));
        }
        let text = fs::read_to_string(&absolute).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut versions = Vec::new();
        match name {
            "Cargo.toml" => {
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
                let metadata: Value = serde_json::from_str(&metadata)
                    .map_err(|e| format!("invalid cargo metadata: {e}"))?;
                let packages = metadata["packages"]
                    .as_array()
                    .ok_or("missing Cargo packages")?;
                for package in packages {
                    if package["manifest_path"]
                        .as_str()
                        .is_some_and(|p| Path::new(p) == absolute)
                    {
                        versions.push(
                            package["version"]
                                .as_str()
                                .ok_or("missing Cargo package version")?
                                .to_owned(),
                        );
                    }
                }
            }
            "package.json" => {
                let json: Value =
                    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
                if let Some(version) = json.get("version") {
                    versions.push(
                        version
                            .as_str()
                            .ok_or_else(|| format!("{}: version must be a string", path.display()))?
                            .to_owned(),
                    );
                }
            }
            "pyproject.toml" => {
                let doc = text
                    .parse::<DocumentMut>()
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                let project = doc.get("project");
                if project
                    .and_then(|p| p.get("dynamic"))
                    .and_then(|v| v.as_array())
                    .is_some_and(|v| v.iter().any(|v| v.as_str() == Some("version")))
                {
                    unavailable = Some((path, "dynamic version"));
                    continue;
                }
                let project_version = project.and_then(|p| p.get("version"));
                let poetry_version = doc
                    .get("tool")
                    .and_then(|t| t.get("poetry"))
                    .and_then(|p| p.get("version"));
                if project.and_then(|p| p.get("name")).is_some()
                    && project_version.is_none()
                    && poetry_version.is_none()
                {
                    unavailable = Some((path, "no static version"));
                    continue;
                }
                for item in [project_version, poetry_version].into_iter().flatten() {
                    versions.push(
                        item.as_str()
                            .ok_or_else(|| format!("{}: version must be a string", path.display()))?
                            .to_owned(),
                    );
                }
            }
            _ => unreachable!(),
        }
        for raw in versions {
            let parsed = Version::parse(&raw).map_err(|e| {
                format!("{}: cannot infer version from {raw:?}: {e}", path.display())
            })?;
            if !parsed.pre.is_empty() || !parsed.build.is_empty() {
                return Err(format!(
                    "{}: cannot infer a release from prerelease or build version {raw}; specify a release version",
                    path.display()
                ));
            }
            if let Some((previous, source)) = &current {
                if *previous != parsed {
                    return Err(format!(
                        "conflicting versions: {} has {previous}, {} has {parsed}; specify a release version",
                        source.display(),
                        path.display()
                    ));
                }
            } else {
                current = Some((parsed, path));
            }
        }
    }
    if let (Some(_), Some((path, reason))) = (&current, unavailable) {
        return Err(format!(
            "{}: {reason} cannot be checked against other manifests; specify a release version",
            path.display()
        ));
    }
    let mut version = match current {
        Some((version, _)) => version,
        None => {
            let context = unavailable
                .map(|(path, reason)| format!("{}: {reason}; ", path.display()))
                .unwrap_or_default();
            super::history::current_version(root)
                .map_err(|error| format!("{context}cannot infer a version from Git history: {error}"))?
                .ok_or_else(|| format!("{context}cannot infer a version from manifests or Git history; specify a release version"))?
        }
    };
    match selection {
        VersionSelection::Patch => {
            version.patch = version
                .patch
                .checked_add(1)
                .ok_or("patch version overflow")?;
        }
        VersionSelection::Minor => {
            version.minor = version
                .minor
                .checked_add(1)
                .ok_or("minor version overflow")?;
            version.patch = 0;
        }
        VersionSelection::Major => {
            version.major = version
                .major
                .checked_add(1)
                .ok_or("major version overflow")?;
            version.minor = 0;
            version.patch = 0;
        }
        VersionSelection::Explicit(_) => unreachable!(),
    }
    Ok(version.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn infers_bumps_only_from_consistent_included_manifests() {
        let root = std::env::temp_dir().join(format!(
            "githelpers-version-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("package.json"), r#"{"version":"1.2.3"}"#).expect("package");
        fs::write(
            root.join("pyproject.toml"),
            "[project]\nname = 'example'\nversion = '1.2.3'\n",
        )
        .expect("python");
        let files = vec![
            PathBuf::from("package.json"),
            PathBuf::from("pyproject.toml"),
        ];
        let excluded = HashSet::new();
        assert_eq!(
            infer(&root, &files, &excluded, VersionSelection::Patch).unwrap(),
            "1.2.4"
        );
        assert_eq!(
            infer(&root, &files, &excluded, VersionSelection::Minor).unwrap(),
            "1.3.0"
        );
        assert_eq!(
            infer(&root, &files, &excluded, VersionSelection::Major).unwrap(),
            "2.0.0"
        );
        fs::write(
            root.join("pyproject.toml"),
            "[project]\nname = 'example'\nversion = '2.0.0'\n",
        )
        .expect("python");
        assert!(
            infer(&root, &files, &excluded, VersionSelection::Minor)
                .unwrap_err()
                .contains("conflicting versions")
        );
        let excluded = HashSet::from([PathBuf::from("pyproject.toml")]);
        assert_eq!(
            infer(&root, &files, &excluded, VersionSelection::Minor).unwrap(),
            "1.3.0"
        );
        fs::write(
            root.join("package.json"),
            r#"{"version":"1.2.18446744073709551615"}"#,
        )
        .expect("package");
        assert!(
            infer(&root, &files, &excluded, VersionSelection::Patch)
                .unwrap_err()
                .contains("patch version overflow")
        );
        fs::write(root.join("package.json"), r#"{"version":"1.2.3-rc.1"}"#).expect("package");
        assert!(
            infer(&root, &files, &excluded, VersionSelection::Major)
                .unwrap_err()
                .contains("prerelease")
        );
        fs::write(root.join("package.json"), "{}").expect("package");
        assert!(
            infer(&root, &files, &excluded, VersionSelection::Major)
                .unwrap_err()
                .contains("cannot infer")
        );
        fs::write(
            root.join("pyproject.toml"),
            "[project]\nname = 'example'\ndynamic = ['version']\n",
        )
        .expect("python");
        assert!(
            infer(&root, &files, &HashSet::new(), VersionSelection::Minor)
                .unwrap_err()
                .contains("dynamic version")
        );
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn infers_cargo_workspace_inherited_package_version() {
        let root = std::env::temp_dir().join(format!(
            "githelpers-cargo-version-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        fs::create_dir_all(root.join("member/src")).expect("create fixture");
        fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nmembers = ['member']\nresolver = '2'\n[workspace.package]\nversion = '3.4.5'\n",
        )
        .expect("workspace");
        fs::write(
            root.join("member/Cargo.toml"),
            "[package]\nname = 'example'\nversion.workspace = true\nedition = '2021'\n",
        )
        .expect("package");
        fs::write(root.join("member/src/lib.rs"), "").expect("library");
        assert!(
            std::process::Command::new("cargo")
                .args(["generate-lockfile", "--offline"])
                .current_dir(&root)
                .status()
                .expect("cargo")
                .success()
        );
        let files = vec!["Cargo.toml".into(), "member/Cargo.toml".into()];
        assert_eq!(
            infer(&root, &files, &HashSet::new(), VersionSelection::Minor).unwrap(),
            "3.5.0"
        );
        fs::remove_dir_all(root).expect("remove fixture");
    }
}
