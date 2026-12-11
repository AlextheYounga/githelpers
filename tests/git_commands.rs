use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temporary_directory(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time should be after Unix epoch")
        .as_nanos();
    let path = env::temp_dir().join(format!("githelpers-{name}-{unique}"));
    fs::create_dir(&path).expect("temporary directory should be created");
    path
}

fn run_git(directory: &Path, arguments: &[&str]) {
    let status = Command::new("git")
        .args(arguments)
        .current_dir(directory)
        .status()
        .expect("git should run");
    assert!(
        status.success(),
        "git command should succeed: {arguments:?}"
    );
}

fn githelpers(directory: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_githelpers"))
        .args(arguments)
        .current_dir(directory)
        .output()
        .expect("githelpers should run")
}

fn initialize_repository(directory: &Path) {
    run_git(directory, &["init", "-b", "main"]);
    run_git(directory, &["config", "user.name", "Test Author"]);
    run_git(directory, &["config", "user.email", "test@example.com"]);
}

fn commit_file(directory: &Path, path: &str, contents: &str, message: &str) {
    fs::write(directory.join(path), contents).expect("file should be written");
    run_git(directory, &["add", path]);
    run_git(directory, &["commit", "-m", message]);
}

#[test]
fn authors_report_lines_attributed_to_each_author() {
    let directory = temporary_directory("authors");
    initialize_repository(&directory);
    commit_file(&directory, "first.txt", "one\ntwo\n", "add first file");
    run_git(&directory, &["config", "user.name", "Second Author"]);
    commit_file(&directory, "second.txt", "three\n", "add second file");

    let output = githelpers(&directory, &["authors"]);
    fs::remove_dir_all(directory).expect("temporary directory should be removed");

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "Second Author 1\nTest Author 2\n"
    );
}

#[test]
fn loc_prints_the_total_lines_in_tracked_files_only() {
    let directory = temporary_directory("loc");
    initialize_repository(&directory);
    commit_file(&directory, "first.txt", "one\ntwo\n", "add first file");
    commit_file(
        &directory,
        "second.txt",
        "three",
        "add second file without trailing newline",
    );
    fs::write(directory.join("untracked.txt"), "ignored\nignored\n")
        .expect("untracked file should be written");
    fs::write(directory.join("first.txt"), "one\ntwo\nfour\n")
        .expect("tracked file should be editable");

    let output = githelpers(&directory, &["loc"]);
    fs::remove_dir_all(directory).expect("temporary directory should be removed");

    assert!(output.status.success(), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "4\n");
}

#[test]
fn merged_lists_candidates_and_merged_clean_deletes_them() {
    let directory = temporary_directory("merged");
    initialize_repository(&directory);
    commit_file(&directory, "README.md", "contents\n", "initial commit");
    run_git(&directory, &["branch", "merged"]);

    let listed = githelpers(&directory, &["merged"]);
    assert!(listed.status.success());
    assert_eq!(String::from_utf8_lossy(&listed.stdout), "merged\n");
    assert!(String::from_utf8_lossy(&listed.stderr).contains("merged clean"));
    run_git(
        &directory,
        &["show-ref", "--verify", "--quiet", "refs/heads/merged"],
    );

    let deleted = githelpers(&directory, &["merged", "clean"]);
    fs::remove_dir_all(directory).expect("temporary directory should be removed");

    assert!(deleted.status.success());
    assert!(String::from_utf8_lossy(&deleted.stdout).contains("merged"));
}

#[test]
fn file_created_reports_the_creation_commit_after_a_rename() {
    let directory = temporary_directory("file-created");
    initialize_repository(&directory);
    commit_file(
        &directory,
        "original.txt",
        "contents\n",
        "add original file",
    );
    let creation_commit = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(&directory)
        .output()
        .expect("git should run");
    run_git(&directory, &["mv", "original.txt", "renamed.txt"]);
    run_git(&directory, &["commit", "-m", "rename file"]);

    let output = githelpers(&directory, &["file-created", "renamed.txt"]);
    fs::remove_dir_all(directory).expect("temporary directory should be removed");

    assert!(output.status.success(), "{output:?}");
    let creation_commit = String::from_utf8_lossy(&creation_commit.stdout);
    assert!(String::from_utf8_lossy(&output.stdout).starts_with(creation_commit.trim()));
}

#[test]
fn latest_shows_history_from_multiple_branches() {
    let directory = temporary_directory("latest");
    initialize_repository(&directory);
    commit_file(&directory, "base.txt", "base\n", "base commit");
    run_git(&directory, &["checkout", "-b", "feature"]);
    commit_file(&directory, "feature.txt", "feature\n", "feature commit");
    run_git(&directory, &["checkout", "main"]);
    commit_file(&directory, "main.txt", "main\n", "main commit");

    let output = githelpers(&directory, &["latest"]);
    fs::remove_dir_all(directory).expect("temporary directory should be removed");

    assert!(output.status.success(), "{output:?}");
    let log = String::from_utf8_lossy(&output.stdout);
    assert!(log.contains("base commit"));
    assert!(log.contains("feature commit"));
    assert!(log.contains("main commit"));
}

#[test]
fn sync_creates_missing_origin_tracking_branches() {
    let directory = temporary_directory("sync");
    let remote = directory.join("remote.git");
    let source = directory.join("source");
    let clone = directory.join("clone");
    fs::create_dir(&source).expect("source directory should be created");
    run_git(
        &directory,
        &["init", "--bare", remote.to_str().expect("UTF-8 path")],
    );
    initialize_repository(&source);
    commit_file(&source, "README.md", "contents\n", "initial commit");
    run_git(
        &source,
        &[
            "remote",
            "add",
            "origin",
            remote.to_str().expect("UTF-8 path"),
        ],
    );
    run_git(&source, &["push", "-u", "origin", "main"]);
    run_git(
        &directory,
        &[
            "--git-dir",
            remote.to_str().expect("UTF-8 path"),
            "symbolic-ref",
            "HEAD",
            "refs/heads/main",
        ],
    );
    run_git(&source, &["branch", "feature"]);
    run_git(&source, &["push", "origin", "feature"]);
    run_git(
        &directory,
        &[
            "clone",
            remote.to_str().expect("UTF-8 path"),
            clone.to_str().expect("UTF-8 path"),
        ],
    );

    let output = githelpers(&clone, &["sync"]);
    let tracking_branch = Command::new("git")
        .args(["show-ref", "--verify", "--quiet", "refs/heads/feature"])
        .current_dir(&clone)
        .status()
        .expect("git should run");
    fs::remove_dir_all(directory).expect("temporary directory should be removed");

    assert!(output.status.success(), "{output:?}");
    assert!(tracking_branch.success());
}

#[test]
fn prune_runs_in_a_repository() {
    let directory = temporary_directory("prune");
    initialize_repository(&directory);
    commit_file(&directory, "README.md", "contents\n", "initial commit");

    let output = githelpers(&directory, &["prune"]);
    fs::remove_dir_all(directory).expect("temporary directory should be removed");

    assert!(output.status.success(), "{output:?}");
}
