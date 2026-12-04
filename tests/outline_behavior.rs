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
fn outline_sorts_and_deduplicates_explicit_files() {
    let project = TempDir::new().unwrap();
    write_project_file(project.path(), "src/z.rs", "pub fn zed() {}\n");
    write_project_file(project.path(), "src/a.rs", "pub fn alpha() {}\n");

    documu()
        .args([
            "outline", "--color", "never", "src/z.rs", "src/a.rs", "src/z.rs",
        ])
        .current_dir(project.path())
        .assert()
        .success()
        .stdout("// src/a.rs\npub fn alpha()\n\n// src/z.rs\npub fn zed()\n");
}

#[test]
fn outline_formats_nested_declarations_exactly() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "src/status.rs",
        "pub enum Status {\n    Active,\n    Suspended { reason: String },\n}\n\nimpl Status {\n    pub fn label(&self) -> &'static str { \"status\" }\n}\n",
    );

    documu()
        .args(["outline", "--color", "never"])
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(
            "// src/status.rs\npub enum Status {\n    Active,\n    Suspended { reason: String },\n}\nimpl Status {\n    pub fn label(&self) -> &'static str\n}\n",
        );
}

#[test]
fn outline_omits_files_without_public_declarations() {
    let project = TempDir::new().unwrap();
    write_project_file(project.path(), "src/private.rs", "fn hidden() {}\n");
    write_project_file(project.path(), "src/empty.rs", "");
    write_project_file(project.path(), "src/note.txt", "pub fn text() {}\n");

    documu()
        .args(["outline", "--color", "never"])
        .current_dir(project.path())
        .assert()
        .success()
        .stdout("");
}

#[test]
fn outline_respects_gitignore_without_a_git_repository() {
    let project = TempDir::new().unwrap();
    write_project_file(project.path(), ".gitignore", "target/\n");
    write_project_file(project.path(), "src/lib.rs", "pub fn shown() {}\n");
    write_project_file(project.path(), "target/gen.rs", "pub fn hidden() {}\n");

    documu()
        .args(["outline", "--color", "never"])
        .current_dir(project.path())
        .assert()
        .success()
        .stdout("// src/lib.rs\npub fn shown()\n")
        .stdout(predicate::str::contains("hidden").not());
}

#[test]
fn outline_reports_a_missing_path_as_an_error() {
    let project = TempDir::new().unwrap();

    documu()
        .args(["outline", "--color", "never", "missing.rs"])
        .current_dir(project.path())
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("error:"))
        .stderr(predicate::str::contains("No such file or directory"));
}
