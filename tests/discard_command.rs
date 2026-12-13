use std::{
    env, fs,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn discard_works_in_repository_without_commits() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time should be after Unix epoch")
        .as_nanos();
    let directory: PathBuf = env::temp_dir().join(format!("githelpers-discard-unborn-{unique}"));
    fs::create_dir(&directory).expect("temporary directory should be created");
    let git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(&directory)
            .output()
            .expect("git should run")
    };
    assert!(git(&["init", "-b", "main"]).status.success());
    fs::write(directory.join("untracked.txt"), "new\n").expect("file should be written");
    fs::write(directory.join("staged.txt"), "staged\n").expect("staged file should be written");
    assert!(git(&["add", "staged.txt"]).status.success());

    let mut child = Command::new(env!("CARGO_BIN_EXE_githelpers"))
        .arg("discard")
        .current_dir(&directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("githelpers should run");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"yes\n")
        .expect("answer should be sent");
    let output = child.wait_with_output().expect("githelpers should finish");

    assert!(output.status.success(), "{output:?}");
    assert!(!directory.join("untracked.txt").exists());
    assert!(!directory.join("staged.txt").exists());
    assert!(git(&["status", "--porcelain"]).stdout.is_empty());
    fs::remove_dir_all(directory).expect("temporary directory should be removed");
}
