#![cfg(unix)]

use std::{fs, os::unix::fs::PermissionsExt, process::Command, time::SystemTime};

#[test]
fn release_regenerates_yarn_classic_lockfile_without_running_scripts() {
    // Exercise the release CLI with real Yarn and local packages: the lockfile
    // must reflect bumped versions without executing package lifecycle scripts.
    // Git Flow is substituted so this test never creates a commit or tag.
    let yarn = Command::new("yarn").arg("--version").output();
    if !yarn.is_ok_and(|output| output.status.success() && output.stdout.starts_with(b"1.")) {
        eprintln!("skipping: Yarn Classic is not installed");
        return;
    }
    let root = std::env::temp_dir().join(format!(
        "githelpers-yarn-{}",
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let repo = root.join("repo");
    let bin = root.join("bin");
    fs::create_dir_all(repo.join("dependency")).unwrap();
    fs::create_dir_all(&bin).unwrap();
    fs::write(repo.join("package.json"), r#"{"name":"example","version":"1.0.0","dependencies":{"dependency":"file:dependency"},"scripts":{"install":"touch script-ran"}}"#).unwrap();
    fs::write(
        repo.join("dependency/package.json"),
        r#"{"name":"dependency","version":"1.0.0"}"#,
    )
    .unwrap();
    fs::write(repo.join("yarn.lock"), "# yarn lockfile v1\n").unwrap();
    for args in [&["init", "-q"][..], &["add", "--all"][..]] {
        let result = Command::new("git")
            .args(args)
            .current_dir(&repo)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let wrapper = bin.join("git");
    fs::write(&wrapper, "#!/bin/sh\ncase \"$1 $2 $3\" in\n 'status --porcelain --untracked-files=all') exit 0;;\n 'rev-parse HEAD ') echo fixture-head; exit 0;;\n 'flow release finish') if [ \"$4\" = '--help' ]; then echo '--no-push --no-pushtag --keepremote --no-fetch'; fi; exit 0;;\n 'flow release start'|'add --all '|'commit -m build: bump version to 1.0.1') exit 0;;\nesac\nexec /usr/bin/git \"$@\"\n").unwrap();
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_githelpers"))
        .args(["release", "--patch"])
        .current_dir(&repo)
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
    let package = fs::read_to_string(repo.join("package.json")).unwrap();
    let lock = fs::read_to_string(repo.join("yarn.lock")).unwrap();
    assert!(package.contains("\"version\": \"1.0.1\""), "{package}");
    assert!(lock.contains("version \"1.0.1\""), "{lock}");
    assert!(!repo.join("script-ran").exists());
    assert!(!repo.join("node_modules").exists());
    // Never let Yarn Classic rewrite a modern lockfile: the formats require
    // different tooling, and a partial release would leave dependencies unsafe.
    fs::write(repo.join("yarn.lock"), "__metadata:\n  version: 8\n").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_githelpers"))
        .args(["release", "--patch"])
        .current_dir(&repo)
        .env(
            "PATH",
            format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()),
        )
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(
        String::from_utf8_lossy(&result.stderr)
            .contains("modern Yarn lockfiles require --update-command")
    );
    assert_eq!(
        fs::read_to_string(repo.join("yarn.lock")).unwrap(),
        "__metadata:\n  version: 8\n"
    );
    // Classic can write workspace-local node_modules despite --modules-folder.
    // Refuse before starting a release rather than alter an existing install.
    fs::write(repo.join("yarn.lock"), "# yarn lockfile v1\n").unwrap();
    fs::write(
        repo.join("package.json"),
        r#"{"name":"example","version":"1.0.1","private":true,"workspaces":["dependency"]}"#,
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_githelpers"))
        .args(["release", "--patch"])
        .current_dir(&repo)
        .env(
            "PATH",
            format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()),
        )
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(
        String::from_utf8_lossy(&result.stderr)
            .contains("Yarn Classic workspaces require --update-command")
    );
    assert!(!repo.join("dependency/node_modules").exists());
    fs::remove_dir_all(root).unwrap();
}
