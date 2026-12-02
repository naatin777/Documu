use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub struct BundledSkill {
    pub name: &'static str,
    pub content: &'static str,
}

pub const SKILLS_DIR: &str = ".agents/skills";

pub const BUNDLED_SKILLS: [BundledSkill; 3] = [
    BundledSkill {
        name: "creating-documu-docs",
        content: include_str!("../.agents/skills/creating-documu-docs/SKILL.md"),
    },
    BundledSkill {
        name: "reviewing-documu-docs",
        content: include_str!("../.agents/skills/reviewing-documu-docs/SKILL.md"),
    },
    BundledSkill {
        name: "reviewing-code-naming",
        content: include_str!("../.agents/skills/reviewing-code-naming/SKILL.md"),
    },
];

fn install_path(skill: &BundledSkill) -> PathBuf {
    Path::new(SKILLS_DIR).join(skill.name).join("SKILL.md")
}

pub fn install(project_dir: &Path) -> io::Result<Vec<PathBuf>> {
    let existing: Vec<PathBuf> = BUNDLED_SKILLS
        .iter()
        .map(install_path)
        .filter(|path| project_dir.join(path).exists())
        .collect();
    if !existing.is_empty() {
        let names = existing
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("files already exist: {names}"),
        ));
    }
    let mut written = Vec::new();
    for skill in &BUNDLED_SKILLS {
        let relative = install_path(skill);
        let path = project_dir.join(&relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        file.write_all(skill.content.as_bytes())?;
        written.push(relative);
    }
    Ok(written)
}

pub fn update(project_dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut written = Vec::new();
    for skill in &BUNDLED_SKILLS {
        let relative = install_path(skill);
        let path = project_dir.join(&relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, skill.content)?;
        written.push(relative);
    }
    Ok(written)
}

pub fn run_install() -> io::Result<()> {
    let project_dir = std::env::current_dir()?;
    for path in install(&project_dir)? {
        println!("Created {}", path.display());
    }
    Ok(())
}

pub fn run_update() -> io::Result<()> {
    let project_dir = std::env::current_dir()?;
    for path in update(&project_dir)? {
        println!("Updated {}", path.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn bundled_skills_cover_every_repo_skill() {
        let skills_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(SKILLS_DIR);
        let repo_skills: BTreeSet<String> = fs::read_dir(&skills_dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.join("SKILL.md").is_file())
            .map(|path| path.file_name().unwrap().to_str().unwrap().to_string())
            .collect();
        let bundled: BTreeSet<String> = BUNDLED_SKILLS
            .iter()
            .map(|skill| skill.name.to_string())
            .collect();

        assert_eq!(bundled, repo_skills);
    }
}
