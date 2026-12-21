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
