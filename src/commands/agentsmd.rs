use std::{fs::OpenOptions, io::Write, path::Path};

use inquire::Select;

const AGENT_TEMPLATES: &[(&str, &str)] = &[
    (
        "genericdev",
        include_str!("../../templates/agentsmd/genericdev.md"),
    ),
    (
        "ponytail",
        include_str!("../../templates/agentsmd/ponytail.md"),
    ),
    (
        "wisedev",
        include_str!("../../templates/agentsmd/wisedev.md"),
    ),
];

pub fn run() -> Result<(), String> {
    let destination = Path::new("AGENTS.md");
    if destination.exists() {
        return Err("`AGENTS.md` already exists; refusing to overwrite it".to_owned());
    }

    let choices = AGENT_TEMPLATES
        .iter()
        .map(|(name, _)| *name)
        .collect::<Vec<_>>();
    let selection = Select::new("Choose an AGENTS.md template:", choices)
        .prompt()
        .map_err(|error| format!("template selection cancelled: {error}"))?;
    let template = AGENT_TEMPLATES
        .iter()
        .find(|(name, _)| *name == selection)
        .ok_or("selected AGENTS.md template was not found")?;

    write_template(destination, template.1)?;
    println!("created AGENTS.md from {}", template.0);
    Ok(())
}

fn write_template(destination: &Path, contents: &str) -> Result<(), String> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
        .and_then(|mut file| file.write_all(contents.as_bytes()))
        .map_err(|error| format!("write {}: {error}", destination.display()))
}

#[cfg(test)]
mod tests {
    use std::{
        env, fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    use super::write_template;

    fn temporary_directory(name: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be after Unix epoch")
            .as_nanos();
        let path = env::temp_dir().join(format!("githelpers-{name}-{unique}"));
        fs::create_dir(&path).expect("temporary directory should be created");
        path
    }

    #[test]
    fn writes_a_template_without_overwriting_an_existing_agents_file() {
        let directory = temporary_directory("agentsmd");
        let destination = directory.join("AGENTS.md");

        write_template(&destination, "first template\n").expect("template should be written");
        let second_write = write_template(&destination, "second template\n");
        let contents = fs::read_to_string(&destination).expect("template should be readable");
        fs::remove_dir_all(directory).expect("temporary directory should be removed");

        assert!(second_write.is_err());
        assert_eq!(contents, "first template\n");
    }
}
