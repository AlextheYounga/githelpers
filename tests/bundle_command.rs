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
