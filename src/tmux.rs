use std::{env, fmt, path::Path, process::Command};

use inquire::{Select, Text};

use crate::worktree::Worktree;

#[derive(Clone)]
enum SessionChoice {
    Existing(String),
    Create,
}

impl fmt::Display for SessionChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Existing(name) => formatter.write_str(name),
            Self::Create => formatter.write_str("Create new session..."),
        }
    }
}

pub fn open_worktree(worktree: &Worktree) -> Result<(), String> {
    let window_name = worktree.window_name();

    if env::var_os("TMUX").is_some()
        && let Ok(session_name) = current_session()
    {
        return create_window_in_current_session(&session_name, &window_name, &worktree.path);
    }

    let inside_tmux = env::var_os("TMUX").is_some();
    match prompt_for_session()? {
        SessionChoice::Existing(session_name) => {
            let window_id = create_detached_window(&session_name, &window_name, &worktree.path)?;
            activate_window(&session_name, &window_id, inside_tmux)
        }
        SessionChoice::Create => {
            let session_name = prompt_for_new_session_name()?;
            let window_id = create_session(&session_name, &window_name, &worktree.path)?;
            activate_window(&session_name, &window_id, inside_tmux)
        }
    }
}

fn current_session() -> Result<String, String> {
    let output = Command::new("tmux")
        .args(["display-message", "-p", "#{session_name}"])
        .output()
        .map_err(|error| format!("determine current tmux session: {error}"))?;

    output_value(output, "determine current tmux session")
}

fn prompt_for_session() -> Result<SessionChoice, String> {
    let mut choices = list_sessions()?
        .into_iter()
        .map(SessionChoice::Existing)
        .collect::<Vec<_>>();

    if choices.is_empty() {
        return Ok(SessionChoice::Create);
    }

    choices.push(SessionChoice::Create);
    Select::new("Select tmux session:", choices)
        .prompt()
        .map_err(|error| format!("tmux session selection cancelled: {error}"))
}

fn list_sessions() -> Result<Vec<String>, String> {
    let output = Command::new("tmux")
        .args(["list-sessions", "-F", "#{session_name}"])
        .output()
        .map_err(|error| format!("list tmux sessions: {error}"))?;

    if output.status.success() {
        return Ok(parse_sessions(&String::from_utf8_lossy(&output.stdout)));
    }

    let error = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    if no_tmux_server(&error) {
        Ok(Vec::new())
    } else {
        Err(command_failure("list tmux sessions", &error))
    }
}

fn parse_sessions(output: &str) -> Vec<String> {
    output
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

fn no_tmux_server(error: &str) -> bool {
    error.contains("no server running")
        || error.contains("failed to connect to server")
        || error.contains("error connecting to")
}

fn prompt_for_new_session_name() -> Result<String, String> {
    let name = Text::new("New tmux session name:")
        .prompt()
        .map_err(|error| format!("tmux session creation cancelled: {error}"))?;

    validate_session_name(&name)
}

fn validate_session_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("tmux session name cannot be empty".to_owned());
    }
    if name.contains(['.', ':']) {
        return Err("tmux session name cannot contain '.' or ':'".to_owned());
    }

    Ok(name.to_owned())
}

fn create_window_in_current_session(
    session_name: &str,
    window_name: &str,
    worktree_path: &Path,
) -> Result<(), String> {
    let target = format!("{session_name}:");
    let status = Command::new("tmux")
        .args(["new-window", "-t", &target, "-n", window_name, "-c"])
        .arg(worktree_path)
        .status()
        .map_err(|error| format!("create tmux window: {error}"))?;

    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "tmux failed to create window '{window_name}' in session '{session_name}'"
        ))
    }
}

fn create_detached_window(
    session_name: &str,
    window_name: &str,
    worktree_path: &Path,
) -> Result<String, String> {
    let target = format!("{session_name}:");
    let output = Command::new("tmux")
        .args([
            "new-window",
            "-d",
            "-P",
            "-F",
            "#{window_id}",
            "-t",
            &target,
            "-n",
            window_name,
            "-c",
        ])
        .arg(worktree_path)
        .output()
        .map_err(|error| format!("create tmux window: {error}"))?;

    output_value(output, "create tmux window")
}

fn create_session(
    session_name: &str,
    window_name: &str,
    worktree_path: &Path,
) -> Result<String, String> {
    let output = Command::new("tmux")
        .args([
            "new-session",
            "-d",
            "-P",
            "-F",
            "#{window_id}",
            "-s",
            session_name,
            "-n",
            window_name,
            "-c",
        ])
        .arg(worktree_path)
        .output()
        .map_err(|error| format!("create tmux session: {error}"))?;

    output_value(output, "create tmux session")
}

fn activate_window(session_name: &str, window_id: &str, inside_tmux: bool) -> Result<(), String> {
    let action = if inside_tmux {
        "switch-client"
    } else {
        "attach-session"
    };
    let status = Command::new("tmux")
        .args([
            action,
            "-t",
            session_name,
            ";",
            "select-window",
            "-t",
            window_id,
        ])
        .status()
        .map_err(|error| format!("open tmux session: {error}"))?;

    if status.success() {
        Ok(())
    } else {
        Err(format!("tmux failed to open session '{session_name}'"))
    }
}

fn output_value(output: std::process::Output, operation: &str) -> Result<String, String> {
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(command_failure(operation, &error));
    }

    let value = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if value.is_empty() {
        Err(format!("{operation}: tmux returned no value"))
    } else {
        Ok(value)
    }
}

fn command_failure(operation: &str, error: &str) -> String {
    if error.is_empty() {
        format!("{operation}: tmux command failed")
    } else {
        format!("{operation}: {error}")
    }
}

#[cfg(test)]
mod tests {
    use super::{no_tmux_server, parse_sessions, validate_session_name};

    #[test]
    fn parses_available_tmux_sessions() {
        assert_eq!(
            parse_sessions("development\n\n dotfiles \n"),
            ["development", "dotfiles"]
        );
    }

    #[test]
    fn recognizes_tmux_without_a_running_server() {
        assert!(no_tmux_server(
            "no server running on /tmp/tmux-1000/default"
        ));
        assert!(no_tmux_server(
            "error connecting to /tmp/tmux-1000/default (No such file or directory)"
        ));
    }

    #[test]
    fn validates_new_session_names() {
        assert_eq!(
            validate_session_name(" project ").expect("name should be valid"),
            "project"
        );
        assert!(validate_session_name("").is_err());
        assert!(validate_session_name("project.test").is_err());
        assert!(validate_session_name("project:test").is_err());
    }
}
