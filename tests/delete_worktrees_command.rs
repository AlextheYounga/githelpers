use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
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

#[test]
fn delete_worktrees_removes_linked_worktrees_but_preserves_current_checkout() {
    let directory = temporary_directory("delete-worktrees");
    let linked = directory.join("linked");
    run_git(&directory, &["init", "-b", "main"]);
    run_git(&directory, &["config", "user.email", "test@example.com"]);
    run_git(&directory, &["config", "user.name", "Test User"]);
    fs::write(directory.join("file"), "content").expect("file should be written");
    run_git(&directory, &["add", "file"]);
    run_git(&directory, &["commit", "-m", "initial"]);
    run_git(
        &directory,
        &[
            "worktree",
            "add",
            linked.to_str().expect("UTF-8 path"),
            "-b",
            "linked",
        ],
    );

    let output = Command::new(env!("CARGO_BIN_EXE_githelpers"))
        .args(["delete-worktrees"])
        .current_dir(&directory)
        .output()
        .expect("githelpers should run");

    assert!(
        output.status.success(),
        "command should succeed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(directory.exists());
    assert!(!linked.exists());

    let worktree_list = Command::new("git")
        .args(["worktree", "list"])
        .current_dir(&directory)
        .output()
        .expect("git should run");
    let worktree_list = String::from_utf8_lossy(&worktree_list.stdout);
    assert!(!worktree_list.contains("linked"));

    fs::remove_dir_all(directory).expect("temporary directory should be removed");
}
