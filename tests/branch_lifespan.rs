use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

// Compare real local refs in a separate repository, without creating commits:
// a branch at an ancestor must report that ancestor as its common history,
// rather than presenting its current name as a recorded branch origin.
#[test]
fn lifespan_compares_local_branches_with_the_selected_base() {
    let path = std::env::temp_dir().join(format!(
        "githelpers-lifespan-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .args(args)
            .current_dir(&path)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    git(&["init", "-b", "main"]);
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    git(&["fetch", source.to_str().unwrap(), "HEAD"]);
    git(&["update-ref", "refs/heads/main", "FETCH_HEAD"]);
    git(&["update-ref", "refs/heads/older", "FETCH_HEAD^"]);
    let ancestor = git(&["rev-parse", "--short", "older"]);
    let distance = git(&["rev-list", "--count", "older..main"]);
    let output = Command::new(env!("CARGO_BIN_EXE_githelpers"))
        .args(["branch", "lifespan"])
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains(&format!(
            "older (ahead 0, behind {distance})\n  │  └─ common: {ancestor}"
        )),
        "{text}"
    );
    let output = Command::new(env!("CARGO_BIN_EXE_githelpers"))
        .args(["branch", "lifespan", "older"])
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains(&format!("main (ahead {distance}, behind 0)")),
        "{text}"
    );
    fs::remove_dir_all(path).unwrap();
}
