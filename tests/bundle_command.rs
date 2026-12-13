use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Repository(PathBuf);

impl Repository {
    fn new() -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("githelpers-bundle-{unique}"));
        fs::create_dir(&path).expect("create temporary repository");
        let repo = Self(path);
        repo.git(&["init", "-b", "main"]);
        repo.git(&["config", "user.name", "Test Author"]);
        repo.git(&["config", "user.email", "test@example.com"]);
        repo
    }

    fn git(&self, args: &[&str]) {
        let status = Command::new("git")
            .args(args)
            .current_dir(&self.0)
            .status()
            .expect("run git");
        assert!(status.success(), "git {args:?}");
    }

    fn bundle(&self, directory: &Path) -> Output {
        Command::new(env!("CARGO_BIN_EXE_githelpers"))
            .arg("bundle")
            .current_dir(directory)
            .output()
            .expect("run githelpers")
    }

    fn bundle_name(&self) -> String {
        format!(
            "{}.bundle",
            self.0.file_name().expect("name").to_string_lossy()
        )
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("remove temporary repository");
    }
}

#[test]
fn bundle_from_subdirectory_contains_all_refs_and_uses_repository_name() {
    let repo = Repository::new();
    fs::write(repo.0.join("tracked.txt"), "committed").expect("write file");
    repo.git(&["add", "tracked.txt"]);
    repo.git(&["commit", "-m", "initial"]);
    repo.git(&["branch", "other"]);
    repo.git(&["tag", "v1"]);
    let remote = repo.0.join(".git/test-remote.git");
    repo.git(&["init", "--bare", remote.to_str().expect("remote path")]);
    repo.git(&[
        "remote",
        "add",
        "origin",
        remote.to_str().expect("remote path"),
    ]);
    repo.git(&["push", "origin", "--all"]);
    repo.git(&["push", "origin", "--tags"]);
    repo.git(&["update-ref", "-d", "refs/remotes/origin/other"]);
    let nested = repo.0.join("nested");
    fs::create_dir(&nested).expect("create nested directory");

    let result = repo.bundle(&nested);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let bundle = nested.join(repo.bundle_name());
    let refs = Command::new("git")
        .args(["bundle", "list-heads"])
        .arg(&bundle)
        .output()
        .expect("inspect bundle");
    assert!(refs.status.success());
    let refs = String::from_utf8_lossy(&refs.stdout);
    assert!(refs.contains("refs/heads/main"));
    assert!(refs.contains("refs/heads/other"));
    assert!(refs.contains("refs/remotes/origin/other"));
    assert!(refs.contains("refs/tags/v1"));
    repo.git(&["bundle", "verify", bundle.to_str().expect("bundle path")]);

    let original = fs::read(&bundle).expect("read bundle");
    let second = repo.bundle(&nested);
    assert!(!second.status.success());
    assert_eq!(fs::read(&bundle).expect("read original bundle"), original);
}

#[test]
fn failed_fetch_does_not_create_a_bundle() {
    let repo = Repository::new();
    repo.git(&[
        "remote",
        "add",
        "origin",
        "/nonexistent/githelpers-test-remote",
    ]);
    let result = repo.bundle(&repo.0);
    assert!(!result.status.success());
    assert!(!repo.0.join(repo.bundle_name()).exists());
}

#[test]
fn empty_repository_does_not_leave_an_incomplete_bundle() {
    let repo = Repository::new();
    let remote = repo.0.join(".git/empty-remote.git");
    repo.git(&["init", "--bare", remote.to_str().expect("remote path")]);
    repo.git(&[
        "remote",
        "add",
        "origin",
        remote.to_str().expect("remote path"),
    ]);
    let result = repo.bundle(&repo.0);
    assert!(!result.status.success());
    assert!(!repo.0.join(repo.bundle_name()).exists());
}
