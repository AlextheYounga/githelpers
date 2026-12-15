use std::process::Command;

#[test]
fn release_requires_exactly_one_version_selection() {
    for args in [
        vec!["release"],
        vec!["release", "--minor", "--major"],
        vec!["release", "--patch", "--minor"],
        vec!["release", "--patch", "--major"],
        vec!["release", "1.2.3", "--patch"],
        vec!["release", "1.2.3", "--minor"],
        vec!["release", "1.2.3", "--major"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_githelpers"))
            .args(&args)
            .output()
            .expect("run githelpers");
        assert_eq!(output.status.code(), Some(2), "{args:?}");
    }
}
