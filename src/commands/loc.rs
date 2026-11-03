use std::{
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
    process::Command,
};

pub fn run() -> Result<(), String> {
    let files = tracked_files()?;
    let mut total = 0_u64;

    for file in files {
        match file.symlink_metadata() {
            Ok(metadata) if metadata.is_file() => {
                total += count_lines(&file)
                    .map_err(|error| format!("read tracked file {}: {error}", file.display()))?;
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(format!("inspect tracked file {}: {error}", file.display()));
            }
        }
    }

    println!("{total}");
    Ok(())
}

fn tracked_files() -> Result<Vec<PathBuf>, String> {
    let output = Command::new("git")
        .args(["ls-files", "-z"])
        .output()
        .map_err(|error| format!("list tracked files: {error}"))?;

    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if error.is_empty() {
            "list tracked files: git command failed".to_owned()
        } else {
            format!("list tracked files: {error}")
        });
    }

    output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(path_from_git)
        .collect()
}

#[cfg(unix)]
fn path_from_git(path: &[u8]) -> Result<PathBuf, String> {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

    Ok(PathBuf::from(OsStr::from_bytes(path)))
}

#[cfg(not(unix))]
fn path_from_git(path: &[u8]) -> Result<PathBuf, String> {
    String::from_utf8(path.to_owned())
        .map(PathBuf::from)
        .map_err(|error| format!("tracked path is not valid UTF-8: {error}"))
}

fn count_lines(path: &Path) -> io::Result<u64> {
    let mut file = File::open(path)?;
    let mut buffer = [0_u8; 16 * 1024];
    let mut count = 0_u64;
    let mut last_byte = None;

    loop {
        let bytes_read = file.read(&mut buffer)?;
        if bytes_read == 0 {
            break;
        }

        count += buffer[..bytes_read]
            .iter()
            .filter(|byte| **byte == b'\n')
            .count() as u64;
        last_byte = Some(buffer[bytes_read - 1]);
    }

    if last_byte.is_some_and(|byte| byte != b'\n') {
        count += 1;
    }

    Ok(count)
}
