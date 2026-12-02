use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn documu() -> Command {
    Command::cargo_bin("documu").unwrap()
}

fn bundled_skill(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(".agents/skills")
        .join(name)
        .join("SKILL.md");
    fs::read_to_string(path).unwrap()
}

fn installed_skill(project: &TempDir, name: &str) -> PathBuf {
    project
        .path()
        .join(".agents/skills")
        .join(name)
        .join("SKILL.md")
}

fn bundled_skill_names() -> Vec<String> {
    let skills_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(".agents/skills");
    let mut names: Vec<String> = fs::read_dir(skills_dir)
        .unwrap()
        .filter_map(|entry| {
            let entry = entry.unwrap();
            entry
                .file_type()
                .unwrap()
                .is_dir()
                .then(|| entry.file_name().to_string_lossy().into_owned())
        })
        .collect();
    names.sort();
    names
}

// documu: verify skills-install-writes-bundled-skills
#[test]
fn skills_install_writes_bundled_skills() {
    let project = TempDir::new().unwrap();

    documu()
        .args(["skills", "install"])
        .current_dir(project.path())
        .assert()
        .success();

    for name in bundled_skill_names() {
        assert_eq!(
            fs::read_to_string(installed_skill(&project, &name)).unwrap(),
            bundled_skill(&name)
        );
    }
}

// documu: verify skills-install-does-not-overwrite-existing-files
#[test]
fn skills_install_fails_when_a_skill_file_exists() {
    let project = TempDir::new().unwrap();
    let existing = installed_skill(&project, "creating-documu-docs");
    fs::create_dir_all(existing.parent().unwrap()).unwrap();
    fs::write(&existing, "edited").unwrap();

    documu()
        .args(["skills", "install"])
        .current_dir(project.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("creating-documu-docs"));

    assert_eq!(fs::read_to_string(&existing).unwrap(), "edited");
    assert!(!installed_skill(&project, "reviewing-documu-docs").exists());
}

// documu: verify skills-update-overwrites-bundled-skills
#[test]
fn skills_update_overwrites_bundled_skills() {
    let project = TempDir::new().unwrap();
    let stale = installed_skill(&project, "creating-documu-docs");
    fs::create_dir_all(stale.parent().unwrap()).unwrap();
    fs::write(&stale, "old").unwrap();
    let own = installed_skill(&project, "my-own-skill");
    fs::create_dir_all(own.parent().unwrap()).unwrap();
    fs::write(&own, "mine").unwrap();

    documu()
        .args(["skills", "update"])
        .current_dir(project.path())
        .assert()
        .success();

    for name in bundled_skill_names() {
        assert_eq!(
            fs::read_to_string(installed_skill(&project, &name)).unwrap(),
            bundled_skill(&name)
        );
    }
    assert_eq!(fs::read_to_string(&own).unwrap(), "mine");
}
