use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command, time::SystemTime};

fn git(root: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn release_uses_reachable_history_when_manifests_are_excluded() {
    // Real historical commits and tags establish the selected version, while a
    // stopped Git Flow start prevents the test from creating a release or commit.
    let root = std::env::temp_dir().join(format!(
        "githelpers-history-{}",
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    let repo = root.join("repo");
    let output = Command::new("git")
        .args([
            "clone",
            "--quiet",
            "--no-tags",
            "--no-checkout",
            env!("CARGO_MANIFEST_DIR"),
            repo.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    git(&repo, &["checkout", "--quiet", "--detach", "b9df94c"]);
    git(
        &repo,
        &[
            "-c",
            "tag.gpgSign=false",
            "tag",
            "-a",
            "99.0.0",
            "f4d620c",
            "-m",
            "unrelated release",
        ],
    );
    git(
        &repo,
        &[
            "-c",
            "tag.gpgSign=false",
            "tag",
            "-a",
            "v9.0.0-rc.1",
            "-m",
            "prerelease",
        ],
    );
    let bin = root.join("bin");
    fs::create_dir(&bin).unwrap();
    let git_wrapper = bin.join("git");
    fs::write(&git_wrapper, "#!/bin/sh\nif [ \"$1 $2 $3\" = 'flow release finish' ]; then echo '--no-push --no-pushtag --keepremote --no-fetch'; exit 0; fi\nif [ \"$1 $2 $3\" = 'flow release start' ]; then echo \"selected version: $4\" >&2; exit 1; fi\nexec /usr/bin/git \"$@\"\n").unwrap();
    fs::set_permissions(&git_wrapper, fs::Permissions::from_mode(0o755)).unwrap();
    let run = || {
        let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
        let output = Command::new(env!("CARGO_BIN_EXE_githelpers"))
            .args([
                "release",
                "--patch",
                "--exclude",
                "Cargo.toml",
                "--update-command",
                "README.md",
            ])
            .current_dir(&repo)
            .env("PATH", path)
            .output()
            .unwrap();
        assert!(!output.status.success());
        String::from_utf8_lossy(&output.stderr).into_owned()
    };
    let result = run();
    assert!(result.contains("selected version: 0.2.2"), "{result}");
    git(
        &repo,
        &[
            "-c",
            "tag.gpgSign=false",
            "tag",
            "-a",
            "v5.4.3",
            "-m",
            "release",
        ],
    );
    let result = run();
    assert!(result.contains("selected version: 5.4.4"), "{result}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn releases_from_tag_history_without_a_versioned_manifest_or_empty_commit() {
    // A repository can publish solely through Git tags: a versionless package
    // manifest and unchanged lockfile must not force a version file or an empty
    // commit. Git Flow is substituted, but real Git history selects the version.
    let root = std::env::temp_dir().join(format!(
        "githelpers-tag-release-{}",
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    let repo = root.join("repo");
    let result = Command::new("git")
        .args([
            "clone",
            "--quiet",
            "--no-checkout",
            env!("CARGO_MANIFEST_DIR"),
            repo.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    git(&repo, &["checkout", "--quiet", "--detach", "b9df94c"]);
    fs::write(repo.join("package.json"), r#"{"private":true}"#).unwrap();
    fs::write(repo.join("yarn.lock"), "# yarn lockfile v1\n").unwrap();
    let bin = root.join("bin");
    fs::create_dir(&bin).unwrap();
    let wrapper = bin.join("git");
    fs::write(&wrapper, "#!/bin/sh\ncase \"$1 $2 $3\" in\n 'status --porcelain --untracked-files=all') exit 0;;\n 'ls-files -z ') printf 'package.json\\0yarn.lock\\0'; exit 0;;\n 'flow release finish') if [ \"$4\" = '--help' ]; then echo '--no-push --no-pushtag --keepremote --no-fetch'; else echo \"$4\" > \"$RELEASE_TRACE\"; fi; exit 0;;\n 'flow release start') exit 0;;\n 'commit -m '*) echo 'unexpected empty commit' >&2; exit 1;;\nesac\nexec /usr/bin/git \"$@\"\n").unwrap();
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).unwrap();
    let yarn = bin.join("yarn");
    fs::write(&yarn, "#!/bin/sh\nif [ \"$1\" = '--version' ]; then echo 1.22.22; exit 0; fi\necho 'unexpected lockfile update' >&2; exit 1\n").unwrap();
    fs::set_permissions(&yarn, fs::Permissions::from_mode(0o755)).unwrap();
    let trace = root.join("finished");
    let result = Command::new(env!("CARGO_BIN_EXE_githelpers"))
        .args(["release", "--patch"])
        .current_dir(&repo)
        .env("RELEASE_TRACE", &trace)
        .env(
            "PATH",
            format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()),
        )
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(fs::read_to_string(trace).unwrap().trim(), "0.2.2");
    assert_eq!(
        fs::read_to_string(repo.join("package.json")).unwrap(),
        r#"{"private":true}"#
    );
}
