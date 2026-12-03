use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

const VALID_PURPOSE: &str = "version: 1\nsummary: sum\naudience: aud\nproblem:\n  failures:\n    - fail\n  root_cause: cause\n  existing_limits:\n    - approach: app\n      limitation: lim\ntarget:\n  change: ch\n  criteria:\n    - crit\nnon_goals:\n    - ng\n";
const VALID_GLOSSARY: &str = "version: 1\nterms: []\n";

fn write_project_file(project: &Path, relative: &str, content: &str) {
    let path = project.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn create_valid_project() -> TempDir {
    let project = TempDir::new().unwrap();
    write_project_file(project.path(), "documu.yml", "version: 1\ndocs_dir: docs\n");
    write_project_file(project.path(), "docs/purpose.yml", VALID_PURPOSE);
    write_project_file(project.path(), "docs/glossary.yml", VALID_GLOSSARY);
    project
}

fn documu() -> Command {
    Command::cargo_bin("documu").unwrap()
}

// documu: verify diagnostics-exit-nonzero
#[test]
fn check_exits_zero_when_all_documents_are_valid() {
    let project = create_valid_project();

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .success();
}

// documu: verify diagnostics-exit-nonzero
#[test]
fn check_exits_nonzero_when_a_document_is_invalid() {
    let project = create_valid_project();
    write_project_file(project.path(), "docs/purpose.yml", "version: 1\n");

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .failure();
}

// documu: verify unknown-goal-reference-is-error
#[test]
fn unknown_goal_reference_is_reported_naming_the_id() {
    let project = create_valid_project();
    write_project_file(
        project.path(),
        "docs/goals/some-goal.yml",
        "version: 1\nstatement: some goal\nrefines:\n  - missing-goal\nresponsibility: software\n",
    );

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("missing-goal"));
}

// documu: verify schema-command-prints-authoritative-schema
#[test]
fn schema_goals_stdout_matches_the_schema_file() {
    let expected = fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schemas/goals.schema.yaml"
    ))
    .unwrap();

    let assert = documu().args(["schema", "goals"]).assert().success();
    assert_eq!(assert.get_output().stdout, expected);
}

// documu: verify empty-document-file-is-reported-as-empty
#[test]
fn empty_document_file_is_reported_as_empty() {
    let project = create_valid_project();
    write_project_file(project.path(), "docs/purpose.yml", "");

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("purpose.yml"))
        .stderr(predicate::str::contains("empty"));
}

// documu: verify init-does-not-overwrite-existing-files
#[test]
fn init_preserves_existing_files_when_they_exist() {
    let project = create_valid_project();
    let config_path = project.path().join("documu.yml");
    let before = fs::read_to_string(&config_path).unwrap();

    documu()
        .arg("init")
        .current_dir(project.path())
        .assert()
        .failure();

    let after = fs::read_to_string(&config_path).unwrap();
    assert_eq!(before, after);
}
