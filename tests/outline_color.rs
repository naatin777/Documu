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

    let colored = documu()
        .args(["outline", "--color", "always"])
        .current_dir(project.path())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let colored = String::from_utf8(colored).unwrap();
    assert!(colored.contains("\x1b[35mpub\x1b[0m"));
    assert!(colored.contains("\x1b[1;34mgreet\x1b[0m"));
    assert!(colored.contains("\x1b[33mString\x1b[0m"));

    let plain = documu()
        .args(["outline", "--color", "never"])
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("\x1b[").not())
        .get_output()
        .stdout
        .clone();
    let plain = String::from_utf8(plain).unwrap();
    assert_eq!(strip_ansi(&colored), plain);
}

fn strip_ansi(text: &str) -> String {
    let mut output = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\x1b' {
            output.push(ch);
            continue;
        }
        for next in chars.by_ref() {
            if next == 'm' {
                break;
            }
        }
    }
    output
}
