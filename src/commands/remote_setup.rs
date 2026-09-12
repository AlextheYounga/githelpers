use std::{
    collections::HashMap,
    ffi::OsStr,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const POST_RECEIVE_HOOK: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/post-receive"));

pub fn run(dry_run: bool, env_file: Option<PathBuf>) -> Result<(), String> {
    let config = Config::read(env_file.as_deref().unwrap_or_else(|| Path::new(".env")))?;
    let ssh = Ssh::new(&config);
    let repository = config.repository.to_string_lossy();
    let worktree = config.worktree.to_string_lossy();
    let hook = config.repository.join("hooks/post-receive");

    let commands = [
        vec![
            "mkdir".to_owned(),
            "-p".to_owned(),
            "--".to_owned(),
            repository.to_string(),
        ],
        vec![
            "git".to_owned(),
            "init".to_owned(),
            "--bare".to_owned(),
            repository.to_string(),
        ],
        vec![
            "git".to_owned(),
            format!("--git-dir={repository}"),
            "config".to_owned(),
            "githelpers.worktree".to_owned(),
            worktree.to_string(),
        ],
        vec![
            "chmod".to_owned(),
            "+x".to_owned(),
            hook.to_string_lossy().into_owned(),
        ],
    ];

    if dry_run {
        for command in &commands[..3] {
            println!("ssh {} {}", config.target(), remote_command(command));
        }
        println!("ssh {} cat > {}", config.target(), shell_quote(&hook));
        println!("ssh {} {}", config.target(), remote_command(&commands[3]));
        return Ok(());
    }

    for command in &commands[..3] {
        ssh.run(command)?;
    }
    ssh.install_hook(&hook)?;
    ssh.run(&commands[3])
}

struct Config {
    worktree: PathBuf,
    repository: PathBuf,
    user: String,
    host: String,
    port: u16,
    password: Option<String>,
}

impl Config {
    fn read(path: &Path) -> Result<Self, String> {
        let values = dotenvy::from_path_iter(path)
            .map_err(|error| format!("read environment file '{}': {error}", path.display()))?
            .collect::<Result<HashMap<_, _>, _>>()
            .map_err(|error| format!("parse environment file '{}': {error}", path.display()))?;

        let worktree = absolute_path(&values, "REMOTE_GIT_WORKTREE")?;
        let repository = absolute_path(&values, "REMOTE_GIT_REPO")?;
        let port: u16 = required(&values, "SSH_PORT")?
            .parse()
            .map_err(|_| "SSH_PORT must be a number between 1 and 65535".to_owned())?;
        if port == 0 {
            return Err("SSH_PORT must be a number between 1 and 65535".to_owned());
        }

        Ok(Self {
            worktree,
            repository,
            user: required(&values, "SSH_USER")?.to_owned(),
            host: required(&values, "SSH_HOST")?.to_owned(),
            port,
            password: values
                .get("SSH_PASSWORD")
                .filter(|value| !value.is_empty())
                .cloned(),
        })
    }

    fn target(&self) -> String {
        format!("{}@{}", self.user, self.host)
    }
}

fn required<'a>(values: &'a HashMap<String, String>, name: &str) -> Result<&'a str, String> {
    values
        .get(name)
        .filter(|value| !value.is_empty())
        .map(String::as_str)
        .ok_or_else(|| format!("missing required variable: {name}"))
}

fn absolute_path(values: &HashMap<String, String>, name: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(required(values, name)?);
    if path.is_absolute() {
        Ok(path)
    } else {
        Err(format!("{name} must be an absolute path"))
    }
}

struct Ssh<'a> {
    config: &'a Config,
}

impl<'a> Ssh<'a> {
    fn new(config: &'a Config) -> Self {
        Self { config }
    }

    fn run(&self, arguments: &[String]) -> Result<(), String> {
        let output = self
            .command(remote_command(arguments))
            .output()
            .map_err(|error| format!("run remote command: {error}"))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(remote_failure(&output.stderr))
        }
    }

    fn install_hook(&self, destination: &Path) -> Result<(), String> {
        let mut child = self
            .command(format!("cat > {}", shell_quote(destination)))
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|error| format!("install remote post-receive hook: {error}"))?;
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| "install remote post-receive hook: unable to open input".to_owned())?;
        stdin
            .write_all(POST_RECEIVE_HOOK)
            .map_err(|error| format!("install remote post-receive hook: {error}"))?;
        drop(stdin);

        let output = child
            .wait_with_output()
            .map_err(|error| format!("install remote post-receive hook: {error}"))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(remote_failure(&output.stderr))
        }
    }

    fn command(&self, remote_command: String) -> Command {
        let mut command = if self.config.password.is_some() {
            let mut command = Command::new("sshpass");
            command.args(["-e", "ssh"]);
            command
        } else {
            Command::new("ssh")
        };

        if let Some(password) = &self.config.password {
            command.env("SSHPASS", password);
        } else {
            command.arg("-o").arg("BatchMode=yes");
        }
        command
            .arg("-p")
            .arg(self.config.port.to_string())
            .args(["-o", "StrictHostKeyChecking=accept-new", "--"])
            .arg(self.config.target())
            .arg(remote_command);
        command
    }
}

fn remote_command(arguments: &[String]) -> String {
    arguments
        .iter()
        .map(shell_quote)
        .collect::<Vec<_>>()
        .join(" ")
}

fn shell_quote(value: impl AsRef<OsStr>) -> String {
    let value = value.as_ref().to_string_lossy();
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}

fn remote_failure(stderr: &[u8]) -> String {
    let error = String::from_utf8_lossy(stderr).trim().to_owned();
    if error.is_empty() {
        "remote command failed".to_owned()
    } else {
        format!("remote command failed: {error}")
    }
}

#[cfg(test)]
mod tests {
    use super::{remote_command, shell_quote};

    #[test]
    fn quotes_remote_shell_arguments() {
        assert_eq!(shell_quote("/srv/it's here"), "'/srv/it'\"'\"'s here'");
        assert_eq!(
            remote_command(&["mkdir".to_owned(), "path with spaces".to_owned()]),
            "'mkdir' 'path with spaces'"
        );
    }
}
