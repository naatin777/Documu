use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

const VALID_PURPOSE: &str = "version: 1\nsummary: sum\naudience: aud\nproblem:\n  failures:\n    - fail\n  root_cause: cause\n  existing_limits:\n    - approach: app\n      limitation: lim\ntarget:\n  change: ch\n  criteria:\n    - crit\nnon_goals:\n    - ng\n";
const VALID_GLOSSARY: &str = "version: 1\nterms: []\n";
const LEAF_GOAL: &str =
    "version: 1\nstatement: leaf\nrefines:\n  - purpose\nresponsibility: software\n";

fn write_project_file(project: &Path, relative: &str, content: &str) {
    let path = project.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn requirement_yaml() -> &'static str {
    "version: 1\nstatement: some requirement\nrealizes:\n  - leaf-goal\nfit_criterion:\n  - given: something\n    when: acting\n    then: result\n"
}

fn create_project_with_requirement(id: &str) -> TempDir {
    let project = TempDir::new().unwrap();
    write_project_file(project.path(), "documu.yml", "version: 1\ndocs_dir: docs\n");
    write_project_file(project.path(), "docs/purpose.yml", VALID_PURPOSE);
    write_project_file(project.path(), "docs/glossary.yml", VALID_GLOSSARY);
    write_project_file(project.path(), "docs/goals/leaf-goal.yml", LEAF_GOAL);
    write_project_file(
        project.path(),
        &format!("docs/requirements/{id}.yml"),
        requirement_yaml(),
    );
    project
}

fn documu() -> Command {
    Command::cargo_bin("documu").unwrap()
}

// documu: verify verify-reference-in-comment-is-recognized
#[test]
fn verify_reference_in_comment_counts_as_reference() {
    let project = create_project_with_requirement("some-requirement");
    write_project_file(
        project.path(),
        "src/main.rs",
        "// documu: verify some-requirement\nfn main() {}\n",
    );

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .success();
}

// documu: verify verify-reference-in-comment-is-recognized
#[test]
fn marker_in_string_literal_does_not_count_as_reference() {
    let project = create_project_with_requirement("some-requirement");
    write_project_file(
        project.path(),
        "src/main.rs",
        "fn main() {\n    let _s = \"documu: verify some-requirement\";\n}\n",
    );

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("some-requirement"));
}

// documu: verify unknown-requirement-reference-is-error
#[test]
fn verify_reference_to_unknown_requirement_is_an_error_naming_the_id() {
    let project = create_project_with_requirement("some-requirement");
    write_project_file(
        project.path(),
        "src/main.rs",
        "// documu: verify some-requirement\n// documu: verify missing-requirement\nfn main() {}\n",
    );

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("missing-requirement"));
}

// documu: verify requirement-without-verify-reference-is-error
#[test]
fn requirement_without_any_verify_reference_is_an_error_naming_the_id() {
    let project = create_project_with_requirement("some-requirement");
    write_project_file(project.path(), "src/main.rs", "fn main() {}\n");

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("some-requirement"));
}
