use std::{collections::HashMap, path::Path};

use semver::Version;

use super::output;

// Only stable release markers on the current history are candidates. A tag
// identifies the release at its commit more directly than its commit subject.
pub fn current_version(root: &Path) -> Result<Option<Version>, String> {
    let refs = output(
        root,
        "git",
        [
            "for-each-ref",
            "--merged=HEAD",
            "--format=%(objectname) %(objecttype) %(*objectname) %(refname:strip=2)",
            "refs/tags",
        ],
    )?;
    let mut tags: HashMap<&str, Vec<Version>> = HashMap::new();
    for line in refs.lines() {
        let mut fields = line.split_whitespace();
        let (Some(object), Some(kind), Some(next)) = (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let (commit, name) = if kind == "tag" {
            let Some(name) = fields.next() else { continue };
            (next, name)
        } else if kind == "commit" {
            (object, next)
        } else {
            continue;
        };
        if let Some(version) = stable_version(name) {
            tags.entry(commit).or_default().push(version);
        }
    }
    let log = output(root, "git", ["log", "--format=%H%x00%s", "HEAD"])?;
    for line in log.lines() {
        let Some((commit, subject)) = line.split_once('\0') else {
            continue;
        };
        if let Some(version) = tags.get(commit).and_then(|versions| versions.iter().max()) {
            return Ok(Some(version.clone()));
        }
        if let Some(version) = subject
            .strip_prefix("build: bump version to ")
            .or_else(|| subject.strip_prefix("Release "))
            .and_then(stable_version)
        {
            return Ok(Some(version));
        }
    }
    Ok(None)
}

fn stable_version(raw: &str) -> Option<Version> {
    let version = Version::parse(raw.strip_prefix('v').unwrap_or(raw)).ok()?;
    (version.pre.is_empty() && version.build.is_empty()).then_some(version)
}
