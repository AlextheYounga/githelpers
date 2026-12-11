use std::{fmt, path::PathBuf, process::Command};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Worktree {
    pub path: PathBuf,
    branch: Option<String>,
}

impl fmt::Display for Worktree {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = self
            .branch
            .as_deref()
            .map(str::to_owned)
            .unwrap_or_else(|| {
                let directory = self
                    .path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("unknown");
                format!("{directory} (detached)")
            });

        write!(formatter, "{name}  [{}]", self.path.display())
    }
}

impl Worktree {
    pub fn branch_name(&self) -> String {
        self.branch
            .clone()
            .unwrap_or_else(|| "detached HEAD".to_owned())
    }

    pub fn window_name(&self) -> String {
        self.branch.clone().unwrap_or_else(|| {
            self.path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("detached")
                .to_owned()
        })
    }
}

pub fn list() -> Result<Vec<Worktree>, String> {
    let output = Command::new("git")
        .args(["worktree", "list", "--porcelain"])
        .output()
        .map_err(|error| format!("run git worktree list: {error}"))?;

    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if error.is_empty() {
            "not in a Git repository".to_owned()
        } else {
            format!("list Git worktrees: {error}")
        });
    }

    Ok(parse_porcelain(&String::from_utf8_lossy(&output.stdout)))
}

fn parse_porcelain(output: &str) -> Vec<Worktree> {
    output.split("\n\n").filter_map(parse_entry).collect()
}

fn parse_entry(entry: &str) -> Option<Worktree> {
    let mut path = None;
    let mut branch = None;
    let mut bare = false;

    for line in entry.lines() {
        if let Some(value) = line.strip_prefix("worktree ") {
            path = Some(PathBuf::from(value));
        } else if let Some(value) = line.strip_prefix("branch refs/heads/") {
            branch = Some(value.to_owned());
        } else if line == "bare" {
            bare = true;
        }
    }

    (!bare).then_some(Worktree {
        path: path?,
        branch,
    })
}

pub fn clean() -> Result<(), String> {
    let current_worktree = current_worktree_path()?;
    let worktrees = list()?;
    let mut removed = 0;

    for candidate in worktrees {
        if candidate.path == current_worktree {
            continue;
        }

        let status = Command::new("git")
            .args(["worktree", "remove", "--force", "--"])
            .arg(&candidate.path)
            .status()
            .map_err(|error| format!("remove worktree {}: {error}", candidate.path.display()))?;

        if !status.success() {
            return Err(format!(
                "remove worktree {}: git worktree remove failed",
                candidate.path.display()
            ));
        }

        println!("removed worktree: {}", candidate.path.display());
        removed += 1;
    }

    if removed == 0 {
        println!("no linked worktrees to remove");
    }

    Ok(())
}

fn current_worktree_path() -> Result<PathBuf, String> {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .map_err(|error| format!("find current Git worktree: {error}"))?;

    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if error.is_empty() {
            "not in a Git repository".to_owned()
        } else {
            format!("find current Git worktree: {error}")
        });
    }

    let path = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if path.is_empty() {
        return Err("find current Git worktree: Git returned an empty path".to_owned());
    }

    Ok(path.into())
}

#[cfg(test)]
mod tests {
    use super::{Worktree, parse_porcelain};
    use std::path::PathBuf;

    #[test]
    fn parses_branches_detached_worktrees_and_paths_with_spaces() {
        let worktrees = parse_porcelain(
            "worktree /repo\nHEAD abc\nbranch refs/heads/main\n\nworktree /repo/.worktrees/feature one\nHEAD def\nbranch refs/heads/feature/one\n\nworktree /repo/.worktrees/detached\nHEAD ghi\ndetached\n",
        );

        assert_eq!(worktrees.len(), 3);
        assert_eq!(worktrees[0].path, PathBuf::from("/repo"));
        assert_eq!(
            worktrees[1].path,
            PathBuf::from("/repo/.worktrees/feature one")
        );
        assert_eq!(
            worktrees[1].to_string(),
            "feature/one  [/repo/.worktrees/feature one]"
        );
        assert_eq!(
            worktrees[2].to_string(),
            "detached (detached)  [/repo/.worktrees/detached]"
        );
    }

    #[test]
    fn excludes_bare_entries() {
        let worktrees = parse_porcelain("worktree /repo.git\nbare\n");

        assert_eq!(worktrees, Vec::<Worktree>::new());
    }

    #[test]
    fn detached_worktree_uses_its_directory_as_the_window_name() {
        let worktree = parse_porcelain("worktree /repo/.worktrees/review\nHEAD abc\ndetached\n")
            .pop()
            .expect("worktree should be parsed");

        assert_eq!(worktree.window_name(), "review");
    }

    #[test]
    fn reports_the_branch_for_a_worktree() {
        let worktree = parse_porcelain(
            "worktree /repo/.worktrees/feature\nHEAD abc\nbranch refs/heads/feat/example\n",
        )
        .pop()
        .expect("worktree should be parsed");

        assert_eq!(worktree.branch_name(), "feat/example");
    }
}
