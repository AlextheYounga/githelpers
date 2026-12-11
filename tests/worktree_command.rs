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

#[test]
fn no_arguments_show_the_same_help_as_the_help_flag() {
    let directory = temporary_directory("help-outside-repository");
    let run = |arguments: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_githelpers"))
            .args(arguments)
            .current_dir(&directory)
            .output()
            .expect("githelpers should run")
    };
    let default = run(&[]);
    let help = run(&["--help"]);
    fs::remove_dir_all(directory).expect("temporary directory should be removed");

    assert!(default.status.success());
    assert_eq!(default.stdout, help.stdout);
    assert!(default.stderr.is_empty());
}

#[test]
fn worktree_command_reports_when_outside_a_repository() {
    let directory = temporary_directory("outside-repository");
    let output = Command::new(env!("CARGO_BIN_EXE_githelpers"))
        .args(["worktree"])
        .current_dir(&directory)
        .output()
        .expect("githelpers should run");
    fs::remove_dir_all(directory).expect("temporary directory should be removed");

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("not a git repository"));
}

#[test]
fn worktree_command_requires_a_terminal_in_a_repository() {
    let directory = temporary_directory("non-interactive");
    run_git(&directory, &["init"]);

    let output = Command::new(env!("CARGO_BIN_EXE_githelpers"))
        .args(["worktree"])
        .current_dir(&directory)
        .output()
        .expect("githelpers should run");
    fs::remove_dir_all(directory).expect("temporary directory should be removed");

    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("interactive worktree selection requires a terminal")
    );
}
