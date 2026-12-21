use std::process::{Command, Output};

fn git(args: &[&str]) -> Result<Output, String> {
    Command::new("git")
        .args(args)
        .output()
        .map_err(|error| format!("run git: {error}"))
}

fn checked_git(args: &[&str]) -> Result<String, String> {
    let output = git(args)?;
    if !output.status.success() {
        return Err(format!(
            "git {}: {}",
            args[0],
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    String::from_utf8(output.stdout)
        .map_err(|_| format!("git {} returned non-UTF-8 output", args[0]))
}

pub fn lifespan(base: &str) -> Result<(), String> {
    // Resolve user input before passing it to other Git commands as a revision.
    let revision = format!("{base}^{{commit}}");
    let base_id = checked_git(&["rev-parse", "--verify", "--end-of-options", &revision])?;
    let base_id = base_id.trim();
    let branches = checked_git(&["for-each-ref", "--format=%(refname)", "refs/heads/"])?;
    let mut lines = Vec::new();

    for branch in branches.lines() {
        let name = branch.strip_prefix("refs/heads/").unwrap_or(branch);
        let merge_base = git(&["merge-base", "--all", base_id, branch])?;
        if !merge_base.status.success() {
            if merge_base.status.code() == Some(1) && merge_base.stderr.is_empty() {
                lines.push(format!("  ├─ {name}: unrelated history"));
                continue;
            }
            return Err(format!(
                "git merge-base: {}",
                String::from_utf8_lossy(&merge_base.stderr).trim()
            ));
        }
        let bases = String::from_utf8(merge_base.stdout)
            .map_err(|_| "git merge-base returned non-UTF-8 output".to_owned())?;
        let range = format!("{base_id}...{branch}");
        let counts = checked_git(&["rev-list", "--left-right", "--count", &range])?;
        let mut counts = counts.split_whitespace();
        let behind = counts.next().ok_or("missing behind count")?;
        let ahead = counts.next().ok_or("missing ahead count")?;
        lines.push(format!("  ├─ {name} (ahead {ahead}, behind {behind})"));
        for common in bases.lines() {
            let description = checked_git(&["show", "-s", "--format=%h %s", common])?;
            lines.push(format!("  │  └─ common: {}", description.trim_end()));
        }
    }

    println!("Base: {base}");
    println!("Common commits are shared history, not necessarily branch creation points.");
    if lines.is_empty() {
        println!("  (no local branches)");
    } else {
        println!("{}", lines.join("\n"));
    }
    Ok(())
}
