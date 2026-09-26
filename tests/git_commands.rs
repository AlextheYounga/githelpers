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
fn countlines_reports_lines_attributed_to_each_author() {
    let directory = temporary_directory("countlines");
    initialize_repository(&directory);
    commit_file(&directory, "first.txt", "one\ntwo\n", "add first file");
    run_git(&directory, &["config", "user.name", "Second Author"]);
    commit_file(&directory, "second.txt", "three\n", "add second file");

    let output = githelpers(&directory, &["countlines"]);
    fs::remove_dir_all(directory).expect("temporary directory should be removed");

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "Second Author 1\nTest Author 2\n"
    );
}

#[test]
fn delete_merged_lists_candidates_before_deleting_them() {
    let directory = temporary_directory("delete-merged");
    initialize_repository(&directory);
    commit_file(&directory, "README.md", "contents\n", "initial commit");
    run_git(&directory, &["branch", "merged"]);

    let listed = githelpers(&directory, &["delete-merged"]);
    assert!(listed.status.success());
    assert_eq!(String::from_utf8_lossy(&listed.stdout), "merged\n");
    assert!(String::from_utf8_lossy(&listed.stderr).contains("--delete"));
    run_git(
        &directory,
        &["show-ref", "--verify", "--quiet", "refs/heads/merged"],
    );

    let deleted = githelpers(&directory, &["delete-merged", "--delete"]);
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
fn pull_all_branches_creates_missing_origin_tracking_branches() {
    let directory = temporary_directory("pull-all-branches");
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

    let output = githelpers(&clone, &["pull-all-branches"]);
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
fn mega_prune_runs_in_a_repository() {
    let directory = temporary_directory("mega-prune");
    initialize_repository(&directory);
    commit_file(&directory, "README.md", "contents\n", "initial commit");

    let output = githelpers(&directory, &["mega-prune"]);
    fs::remove_dir_all(directory).expect("temporary directory should be removed");

    assert!(output.status.success(), "{output:?}");
}

#[test]
fn plan_creates_missing_documents_for_the_current_branch_without_overwriting_them() {
    let directory = temporary_directory("plan");
    initialize_repository(&directory);
    commit_file(&directory, "README.md", "contents\n", "initial commit");
    run_git(&directory, &["checkout", "-b", "feat/planning"]);

    let created = githelpers(&directory, &["plan"]);
    let plans = directory.join("docs/plans/feat/planning");
    let idea = plans.join("01-idea.md");
    assert!(created.status.success(), "{created:?}");
    assert!(idea.is_file());
    assert!(plans.join("02-plan.md").is_file());
    assert!(plans.join("03-tasks.md").is_file());

    fs::write(&idea, "existing idea\n").expect("idea should be editable");
    let repeated = githelpers(&directory, &["plan"]);
    let idea_contents = fs::read_to_string(&idea).expect("idea should be readable");
    fs::remove_dir_all(directory).expect("temporary directory should be removed");

    assert!(repeated.status.success(), "{repeated:?}");
    assert_eq!(idea_contents, "existing idea\n");
}

#[test]
fn plan_creates_documents_in_a_requested_worktree() {
    let directory = temporary_directory("plan-worktree");
    let worktree = directory.join("linked-worktree");
    initialize_repository(&directory);
    commit_file(&directory, "README.md", "contents\n", "initial commit");
    run_git(&directory, &["branch", "feat/planning"]);
    run_git(
        &directory,
        &[
            "worktree",
            "add",
            worktree.to_str().expect("UTF-8 path"),
            "feat/planning",
        ],
    );

    let output = githelpers(&directory, &["plan", "feat/planning"]);
    let plans = worktree.join("docs/plans/feat/planning");

    assert!(output.status.success(), "{output:?}");
    assert!(plans.join("01-idea.md").is_file());
    assert!(plans.join("02-plan.md").is_file());
    assert!(plans.join("03-tasks.md").is_file());
    fs::remove_dir_all(directory).expect("temporary directory should be removed");
}

#[test]
fn plan_rejects_a_branch_without_a_worktree() {
    let directory = temporary_directory("plan-no-worktree");
    initialize_repository(&directory);
    commit_file(&directory, "README.md", "contents\n", "initial commit");
    run_git(&directory, &["branch", "feat/unattached"]);

    let output = githelpers(&directory, &["plan", "feat/unattached"]);
    fs::remove_dir_all(directory).expect("temporary directory should be removed");

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("no worktree found"));
}

#[test]
fn plan_rejects_a_detached_head() {
    let directory = temporary_directory("plan-detached");
    initialize_repository(&directory);
    commit_file(&directory, "README.md", "contents\n", "initial commit");
    run_git(&directory, &["checkout", "--detach"]);

    let output = githelpers(&directory, &["plan"]);
    fs::remove_dir_all(directory).expect("temporary directory should be removed");

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("detached HEAD"));
}

#[test]
fn remote_setup_dry_run_reports_rust_managed_ssh_operations() {
    let directory = temporary_directory("remote-setup");
    let environment_file = directory.join("deployment.env");
    fs::write(
        &environment_file,
        "REMOTE_GIT_WORKTREE=/srv/site\nREMOTE_GIT_REPO=/srv/site.git\nSSH_USER=deploy\nSSH_HOST=example.com\nSSH_PORT=22\n",
    )
    .expect("environment file should be written");

    let output = githelpers(
        &directory,
        &[
            "remote-setup",
            "--dry-run",
            "--env-file",
            environment_file.to_str().expect("UTF-8 path"),
        ],
    );
    fs::remove_dir_all(directory).expect("temporary directory should be removed");

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "ssh deploy@example.com 'mkdir' '-p' '--' '/srv/site.git'\nssh deploy@example.com 'git' 'init' '--bare' '/srv/site.git'\nssh deploy@example.com 'git' '--git-dir=/srv/site.git' 'config' 'githelpers.worktree' '/srv/site'\nssh deploy@example.com cat > '/srv/site.git/hooks/post-receive'\nssh deploy@example.com 'chmod' '+x' '/srv/site.git/hooks/post-receive'\n"
    );
}
