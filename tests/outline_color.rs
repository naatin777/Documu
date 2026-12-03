use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

fn write_project_file(project: &Path, relative: &str, content: &str) {
    let path = project.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn documu() -> Command {
    Command::cargo_bin("documu").unwrap()
}

#[test]
fn outline_color_flag_controls_ansi_sequences() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "src/lib.rs",
        "pub fn greet(name: &str) -> String { name.into() }\n",
    );

    documu()
        .arg("outline")
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("\x1b[").not());

    documu()
        .args(["outline", "--color", "always"])
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("\x1b["));

    documu()
        .args(["outline", "--color", "never"])
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("\x1b[").not());
}
