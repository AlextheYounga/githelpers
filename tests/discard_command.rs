use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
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
    let output = Command::new("git")
        .args(arguments)
        .current_dir(directory)
        .output()
        .expect("git should run");
    assert!(
        output.status.success(),
        "git command should succeed: {arguments:?}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn githelpers(directory: &Path, arguments: &[&str]) -> Output {
    discard_with_answer(directory, arguments, "yes\n")
}

fn discard_with_answer(directory: &Path, arguments: &[&str], answer: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_githelpers"))
        .args(arguments)
        .current_dir(directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("githelpers should run");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(answer.as_bytes())
        .expect("answer should be sent");
    child.wait_with_output().expect("githelpers should finish")
}

fn git_status(directory: &Path) -> String {
    let output = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(directory)
        .output()
        .expect("git should run");
    String::from_utf8_lossy(&output.stdout).to_string()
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
fn discard_restores_tracked_files_and_deletes_untracked_files() {
    let directory = temporary_directory("discard");
    initialize_repository(&directory);
    commit_file(&directory, "tracked.txt", "original\n", "add tracked file");
    commit_file(&directory, "removed.txt", "removed\n", "add removed file");

    fs::write(directory.join("tracked.txt"), "modified\n")
        .expect("tracked file should be editable");
    run_git(&directory, &["add", "tracked.txt"]);
    fs::write(directory.join("staged.txt"), "staged\n").expect("staged file should be written");
    run_git(&directory, &["add", "staged.txt"]);
    fs::write(directory.join("untracked.txt"), "new\n").expect("untracked file should be written");
    run_git(&directory, &["rm", "removed.txt"]);

    let output = githelpers(&directory, &["discard"]);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        fs::read_to_string(directory.join("tracked.txt")).expect("file should be read"),
        "original\n"
    );
    assert_eq!(
        fs::read_to_string(directory.join("removed.txt")).expect("file should be read"),
        "removed\n"
    );
    assert!(!directory.join("staged.txt").exists());
    assert!(!directory.join("untracked.txt").exists());
    assert_eq!(git_status(&directory), "");
    assert!(stdout.contains("deleted: staged.txt"));
    assert!(stdout.contains("deleted: untracked.txt"));

    fs::remove_dir_all(directory).expect("temporary directory should be removed");
}

#[test]
fn discard_keeps_files_ignored_by_git_info_exclude() {
    let directory = temporary_directory("discard-info-exclude");
    initialize_repository(&directory);
    commit_file(&directory, "README.md", "contents\n", "initial commit");
    fs::write(
        directory.join(".git/info/exclude"),
        "*.log\nsecret-key.txt\n",
    )
    .expect("exclude file should be written");
    fs::create_dir(directory.join("foo")).expect("directory should be created");
    fs::write(directory.join("foo/code.txt"), "code\n").expect("file should be written");
    fs::write(directory.join("foo/a.log"), "log\n").expect("ignored file should be written");
    fs::write(directory.join("bar.log"), "log\n").expect("ignored file should be written");
    fs::write(directory.join("secret-key.txt"), "key\n").expect("ignored file should be written");

    let output = githelpers(&directory, &["discard"]);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();

    assert!(output.status.success(), "{output:?}");
    assert!(!directory.join("foo/code.txt").exists());
    assert!(stdout.contains("deleted: foo/code.txt"));
    assert!(directory.join("foo/a.log").exists());
    assert!(directory.join("foo").is_dir());
    assert!(directory.join("bar.log").exists());
    assert!(directory.join("secret-key.txt").exists());

    fs::remove_dir_all(directory).expect("temporary directory should be removed");
}

#[test]
fn discard_keeps_files_ignored_by_gitignore() {
    let directory = temporary_directory("discard-gitignore");
    initialize_repository(&directory);
    commit_file(&directory, ".gitignore", "*.log\n", "add ignore rules");
    commit_file(&directory, "README.md", "contents\n", "initial commit");
    fs::write(directory.join("scratch.log"), "log\n").expect("ignored file should be written");
    fs::create_dir(directory.join("logs")).expect("directory should be created");
    fs::write(directory.join("logs/only.log"), "log\n").expect("ignored file should be written");
    fs::write(directory.join("scratch.txt"), "notes\n").expect("untracked file should be written");

    let output = githelpers(&directory, &["discard"]);

    assert!(output.status.success(), "{output:?}");
    assert!(!directory.join("scratch.txt").exists());
    assert!(directory.join("scratch.log").exists());
    assert!(directory.join("logs/only.log").exists());
    assert!(directory.join("logs").is_dir());

    fs::remove_dir_all(directory).expect("temporary directory should be removed");
}

#[test]
fn discard_removes_untracked_directories_once_empty() {
    let directory = temporary_directory("discard-directories");
    initialize_repository(&directory);
    commit_file(&directory, "README.md", "contents\n", "initial commit");
    fs::create_dir_all(directory.join("nested/sub")).expect("directories should be created");
    fs::write(directory.join("nested/a.txt"), "a\n").expect("file should be written");
    fs::write(directory.join("nested/sub/b.txt"), "b\n").expect("file should be written");

    let output = githelpers(&directory, &["discard"]);

    assert!(output.status.success(), "{output:?}");
    assert!(!directory.join("nested/sub/b.txt").exists());
    assert!(!directory.join("nested").exists());
    assert!(String::from_utf8_lossy(&output.stdout).contains("deleted: nested/sub/b.txt"));

    fs::remove_dir_all(directory).expect("temporary directory should be removed");
}

#[test]
fn discard_keeps_nested_repositories() {
    let directory = temporary_directory("discard-nested-repository");
    initialize_repository(&directory);
    commit_file(&directory, "README.md", "contents\n", "initial commit");
    let nested = directory.join("example");
    fs::create_dir(&nested).expect("nested directory should be created");
    run_git(&nested, &["init"]);
    fs::write(nested.join("nested.txt"), "nested\n").expect("file should be written");

    let output = githelpers(&directory, &["discard"]);

    assert!(output.status.success(), "{output:?}");
    assert!(nested.join("nested.txt").exists());
    assert!(nested.join(".git").is_dir());
    assert!(String::from_utf8_lossy(&output.stdout).contains("nested repository"));

    fs::remove_dir_all(directory).expect("temporary directory should be removed");
}

#[test]
fn discard_preserves_files_ignored_before_gitignore_is_restored() {
    let directory = temporary_directory("discard-modified-gitignore");
    initialize_repository(&directory);
    commit_file(&directory, ".gitignore", "", "initial ignore rules");
    fs::write(directory.join(".gitignore"), "private/\n").expect("ignore rule should be written");
    fs::create_dir(directory.join("private")).expect("private directory");
    fs::write(directory.join("private/notes.txt"), "keep").expect("private file");
    fs::write(directory.join("remove.txt"), "remove").expect("untracked file");

    let output = githelpers(&directory, &["discard"]);

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        fs::read_to_string(directory.join("private/notes.txt")).unwrap(),
        "keep"
    );
    assert_eq!(
        fs::read_to_string(directory.join(".gitignore")).unwrap(),
        ""
    );
    assert!(!directory.join("remove.txt").exists());
    fs::remove_dir_all(directory).expect("temporary directory should be removed");
}

#[test]
fn declining_confirmation_preserves_index_worktree_and_untracked_files() {
    let directory = temporary_directory("discard-declined");
    initialize_repository(&directory);
    commit_file(&directory, "tracked", "original", "initial");
    fs::write(directory.join("tracked"), "changed").unwrap();
    run_git(&directory, &["add", "tracked"]);
    fs::write(directory.join("new file"), "keep").unwrap();
    let before = git_status(&directory);

    let output = discard_with_answer(&directory, &["discard"], "n\n");

    assert!(output.status.success(), "{output:?}");
    assert_eq!(git_status(&directory), before);
    assert_eq!(
        fs::read_to_string(directory.join("tracked")).unwrap(),
        "changed"
    );
    assert_eq!(
        fs::read_to_string(directory.join("new file")).unwrap(),
        "keep"
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("new file"));
    fs::remove_dir_all(directory).expect("temporary directory should be removed");
}

#[test]
fn discard_restores_staged_rename_and_removes_its_new_name() {
    let directory = temporary_directory("discard-rename");
    initialize_repository(&directory);
    commit_file(&directory, "original", "contents", "initial");
    run_git(&directory, &["mv", "original", "renamed"]);

    let output = githelpers(&directory, &["discard"]);

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        fs::read_to_string(directory.join("original")).unwrap(),
        "contents"
    );
    assert!(!directory.join("renamed").exists());
    assert_eq!(git_status(&directory), "");
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn discard_handles_commit_with_no_tracked_files() {
    let directory = temporary_directory("discard-empty-commit");
    initialize_repository(&directory);
    run_git(&directory, &["commit", "--allow-empty", "-m", "empty"]);
    fs::write(directory.join("new"), "new").unwrap();

    let output = githelpers(&directory, &["discard"]);

    assert!(output.status.success(), "{output:?}");
    assert!(!directory.join("new").exists());
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn discard_supports_unusual_file_names() {
    let directory = temporary_directory("discard-file-names");
    initialize_repository(&directory);
    commit_file(&directory, "README.md", "contents\n", "initial commit");
    fs::write(directory.join("my file.txt"), "content\n").expect("file should be written");
    fs::write(directory.join("it's here.txt"), "content\n").expect("file should be written");

    let output = githelpers(&directory, &["discard"]);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();

    assert!(output.status.success(), "{output:?}");
    assert!(!directory.join("my file.txt").exists());
    assert!(!directory.join("it's here.txt").exists());
    assert!(stdout.contains("deleted: my file.txt"));
    assert!(stdout.contains("deleted: it's here.txt"));

    fs::remove_dir_all(directory).expect("temporary directory should be removed");
}

#[test]
fn discard_works_in_repository_without_commits() {
    let directory = temporary_directory("discard-unborn");
    initialize_repository(&directory);
    fs::write(directory.join("untracked.txt"), "new\n").expect("file should be written");
    fs::write(directory.join("staged.txt"), "staged\n").expect("staged file should be written");
    run_git(&directory, &["add", "staged.txt"]);

    let output = githelpers(&directory, &["discard"]);

    assert!(output.status.success(), "{output:?}");
    assert!(!directory.join("untracked.txt").exists());
    assert!(!directory.join("staged.txt").exists());
    assert_eq!(git_status(&directory), "");

    fs::remove_dir_all(directory).expect("temporary directory should be removed");
}
