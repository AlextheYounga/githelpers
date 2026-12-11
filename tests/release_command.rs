use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Repository(PathBuf);

impl Repository {
    fn new() -> Self {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("githelpers-release-{id}"));
        fs::create_dir_all(&path).expect("create repository");
        let repository = Self(path);
        repository.run("git", &["init", "-b", "main"]);
        repository.run("git", &["config", "user.name", "Release Test"]);
        repository.run("git", &["config", "user.email", "release@example.com"]);
        repository
    }

    fn write(&self, path: &str, contents: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
        fs::write(path, contents).expect("write file");
    }

    fn output(&self, program: &str, args: &[&str]) -> Output {
        Command::new(program)
            .args(args)
            .current_dir(&self.0)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .expect("run command")
    }

    fn run(&self, program: &str, args: &[&str]) {
        let output = self.output(program, args);
        assert!(
            output.status.success(),
            "{program} {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn initialize_flow(&self) {
        self.run("git", &["add", "."]);
        self.run("git", &["commit", "-m", "initial"]);
        self.run(
            "git",
            &[
                "flow",
                "init",
                "--defaults",
                "--main",
                "main",
                "--develop",
                "develop",
            ],
        );
        self.run("git", &["switch", "develop"]);
    }

    fn helper(&self, args: &[&str]) -> Output {
        self.output(env!("CARGO_BIN_EXE_githelpers"), args)
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.0.join(path)).expect("read file")
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("remove repository");
    }
}

fn write_cargo_workspace(repo: &Repository) {
    repo.write("Cargo.toml", "[workspace]\nmembers = [\"crates/app\", \"crates/tool\"]\nresolver = \"2\"\n[workspace.package]\nversion = \"0.1.0\"\n");
    repo.write(
        "crates/app/Cargo.toml",
        "[package]\nname = \"app\"\nversion.workspace = true\nedition = \"2021\"\n",
    );
    repo.write("crates/app/src/lib.rs", "");
    repo.write(
        "crates/tool/Cargo.toml",
        "[package]\nname = \"tool\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    repo.write("crates/tool/src/lib.rs", "");
    repo.run("cargo", &["generate-lockfile", "--offline"]);
}

#[test]
fn release_updates_workspace_manifests_and_finishes_without_updating_excluded_package() {
    let repo = Repository::new();
    write_cargo_workspace(&repo);
    repo.write(
        "package.json",
        "{\n  \"name\": \"frontend\",\n  \"version\": \"0.1.0\"\n}\n",
    );
    repo.write(
        "services/tool/pyproject.toml",
        "[project]\nname = \"tool\"\nversion = \"0.1.0\"\n",
    );
    repo.initialize_flow();

    let output = repo.helper(&["release", "1.2.0", "--exclude", "crates/tool/Cargo.toml"]);
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(repo.read("Cargo.toml").contains("1.2.0"));
    assert!(repo.read("crates/tool/Cargo.toml").contains("0.1.0"));
    assert!(repo.read("package.json").contains("1.2.0"));
    assert!(repo.read("services/tool/pyproject.toml").contains("1.2.0"));
    assert!(
        repo.output("git", &["rev-parse", "--verify", "refs/tags/1.2.0"])
            .status
            .success()
    );
    assert!(
        repo.output("git", &["status", "--porcelain"])
            .stdout
            .is_empty()
    );
}

#[test]
fn excluding_an_inherited_cargo_version_fails_before_starting_release() {
    let repo = Repository::new();
    write_cargo_workspace(&repo);
    repo.initialize_flow();
    let output = repo.helper(&["release", "1.2.0", "--exclude", "crates/app/Cargo.toml"]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("inherits its workspace version"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !repo
            .output("git", &["show-ref", "--verify", "refs/heads/release/1.2.0"])
            .status
            .success()
    );
    assert!(
        repo.output("git", &["status", "--porcelain"])
            .stdout
            .is_empty()
    );
}

#[test]
fn dirty_working_tree_is_rejected_before_starting_release() {
    let repo = Repository::new();
    repo.write("package.json", "{\"name\":\"app\",\"version\":\"0.1.0\"}\n");
    repo.initialize_flow();
    repo.write("untracked.txt", "preserve me");
    let output = repo.helper(&["release", "1.2.0"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("working tree must be clean"));
    assert!(Path::new(&repo.0.join("untracked.txt")).exists());
}

#[test]
fn release_updates_a_root_cargo_package_without_a_crates_directory() {
    let repo = Repository::new();
    repo.write(
        "Cargo.toml",
        "[package]\nname = \"single\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    repo.write("src/lib.rs", "");
    repo.run("cargo", &["generate-lockfile", "--offline"]);
    repo.initialize_flow();
    let output = repo.helper(&["release", "2.0.0"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(repo.read("Cargo.toml").contains("2.0.0"));
    assert!(repo.read("Cargo.lock").contains("2.0.0"));
}

#[test]
fn release_regenerates_a_node_lockfile_after_updating_the_package() {
    let repo = Repository::new();
    repo.write(
        "package.json",
        "{ \"name\": \"example\", \"version\": \"0.1.0\" }\n",
    );
    repo.run(
        "npm",
        &[
            "install",
            "--package-lock-only",
            "--ignore-scripts",
            "--no-audit",
            "--no-fund",
        ],
    );
    repo.initialize_flow();
    let output = repo.helper(&["release", "1.3.0"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let lock: serde_json::Value =
        serde_json::from_str(&repo.read("package-lock.json")).expect("valid lock");
    assert_eq!(lock["version"], "1.3.0");
    assert_eq!(lock["packages"][""]["version"], "1.3.0");
}

#[test]
fn failed_project_updater_leaves_release_branch_for_inspection() {
    use std::os::unix::fs::PermissionsExt;

    let repo = Repository::new();
    repo.write("package.json", "{\"name\":\"app\",\"version\":\"0.1.0\"}\n");
    repo.write("update.sh", "#!/bin/sh\nexit 1\n");
    fs::set_permissions(repo.0.join("update.sh"), fs::Permissions::from_mode(0o755))
        .expect("make executable");
    repo.initialize_flow();
    let output = repo.helper(&["release", "1.2.0", "--update-command", "update.sh"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("No rollback was attempted"));
    assert!(
        repo.output("git", &["show-ref", "--verify", "refs/heads/release/1.2.0"])
            .status
            .success()
    );
    assert!(repo.read("package.json").contains("1.2.0"));
}

#[test]
fn release_keeps_excluded_node_and_python_manifest_versions() {
    let repo = Repository::new();
    repo.write(
        "package.json",
        "{\"name\":\"root\",\"version\":\"0.1.0\"}\n",
    );
    repo.write(
        "modules/skip/package.json",
        "{\"name\":\"skip\",\"version\":\"0.1.0\"}\n",
    );
    repo.write(
        "services/skip/pyproject.toml",
        "[project]\nname = \"skip\"\nversion = \"0.1.0\"\n",
    );
    repo.write(
        "services/app/pyproject.toml",
        "[project]\nname = \"app\"\nversion = \"0.1.0\" # release version\n",
    );
    repo.initialize_flow();
    let output = repo.helper(&[
        "release",
        "1.2.0",
        "--exclude",
        "modules/skip/package.json",
        "--exclude",
        "services/skip/pyproject.toml",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(repo.read("modules/skip/package.json").contains("0.1.0"));
    assert!(repo.read("services/skip/pyproject.toml").contains("0.1.0"));
    assert!(
        repo.read("services/app/pyproject.toml")
            .contains("\"1.2.0\" # release version")
    );
}

#[test]
fn release_updates_uv_lock_for_python_project() {
    let repo = Repository::new();
    repo.write("pyproject.toml", "[project]\nname = \"release-example\"\nversion = \"0.1.0\"\nrequires-python = \">=3.11\"\n");
    repo.run("uv", &["lock", "--offline"]);
    repo.initialize_flow();
    let output = repo.helper(&["release", "1.2.0"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(repo.read("uv.lock").contains("version = \"1.2.0\""));
}

#[test]
fn unsupported_lockfile_fails_before_starting_release() {
    let repo = Repository::new();
    repo.write("package.json", "{\"name\":\"app\",\"version\":\"0.1.0\"}\n");
    repo.write("yarn.lock", "# yarn lockfile\n");
    repo.initialize_flow();
    let output = repo.helper(&["release", "1.2.0"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unsupported lockfile yarn.lock"));
    assert!(
        !repo
            .output("git", &["show-ref", "--verify", "refs/heads/release/1.2.0"])
            .status
            .success()
    );
}

#[test]
fn release_a_root_cargo_package_without_a_committed_lockfile() {
    let repo = Repository::new();
    repo.write(
        "Cargo.toml",
        "[package]\nname = \"single\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    repo.write("src/lib.rs", "");
    repo.write(".gitignore", "/Cargo.lock\n");
    repo.initialize_flow();
    let output = repo.helper(&["release", "2.0.0"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(repo.read("Cargo.toml").contains("2.0.0"));
}

#[test]
fn project_updater_can_handle_an_unsupported_lockfile() {
    use std::os::unix::fs::PermissionsExt;
    let repo = Repository::new();
    repo.write("package.json", "{\"name\":\"app\",\"version\":\"0.1.0\"}\n");
    repo.write("yarn.lock", "old version\n");
    repo.write(
        "update.sh",
        "#!/bin/sh\nprintf '%s\\n' \"$1\" > yarn.lock\n",
    );
    fs::set_permissions(repo.0.join("update.sh"), fs::Permissions::from_mode(0o755))
        .expect("make executable");
    repo.initialize_flow();
    let output = repo.helper(&["release", "1.2.0", "--update-command", "update.sh"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(repo.read("yarn.lock"), "1.2.0\n");
}

#[test]
fn release_does_not_apply_a_plan_from_a_different_commit() {
    let repo = Repository::new();
    repo.write("package.json", "{\"name\":\"app\",\"version\":\"0.1.0\"}\n");
    repo.initialize_flow();
    repo.run("git", &["switch", "-c", "feature/other"]);
    repo.write("package.json", "{\"name\":\"app\",\"version\":\"0.5.0\"}\n");
    repo.run("git", &["add", "package.json"]);
    repo.run("git", &["commit", "-m", "feature version"]);
    let output = repo.helper(&["release", "1.2.0"]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("release was started from a different commit")
    );
    assert!(repo.read("package.json").contains("0.1.0"));
}
