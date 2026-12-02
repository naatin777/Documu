use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

const VALID_PURPOSE: &str = "version: 1\nsummary: sum\naudience: aud\nproblem:\n  failures:\n    - fail\n  root_cause: cause\n  existing_limits:\n    - approach: app\n      limitation: lim\ntarget:\n  change: ch\n  criteria:\n    - crit\nnon_goals:\n    - ng\n";
const VALID_GLOSSARY: &str = "version: 1\nterms: []\n";
const LEAF_GOAL: &str =
    "version: 1\nstatement: leaf\nrefines:\n  - purpose\nresponsibility: software\n";

const NO_VERIFY: &str = "version: 1\ndocs_dir: docs\n";
const RUST_SRC_VERIFY: &str = "version: 1\ndocs_dir: docs\nverify:\n  rust:\n    dirs: [src]\n";
const KOTLIN_APP_VERIFY: &str =
    "version: 1\ndocs_dir: docs\nverify:\n  kotlin:\n    dirs: [app/src]\n";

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

fn create_project_with_requirement_and_config(id: &str, documu_yml: &str) -> TempDir {
    let project = TempDir::new().unwrap();
    write_project_file(project.path(), "documu.yml", documu_yml);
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
    let project = create_project_with_requirement_and_config("some-requirement", RUST_SRC_VERIFY);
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
    let project = create_project_with_requirement_and_config("some-requirement", RUST_SRC_VERIFY);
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

// documu: verify verify-scan-targets-come-from-config
#[test]
fn kotlin_verify_reference_in_configured_dir_counts_as_reference() {
    let project = create_project_with_requirement_and_config("some-requirement", KOTLIN_APP_VERIFY);
    write_project_file(
        project.path(),
        "app/src/test/ReceiptTest.kt",
        "// documu: verify some-requirement\nclass ReceiptTest\n",
    );

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .success();
}

// documu: verify verify-scan-targets-come-from-config
#[test]
fn kotlin_verify_reference_in_kts_file_counts_as_reference() {
    let project = create_project_with_requirement_and_config("some-requirement", KOTLIN_APP_VERIFY);
    write_project_file(
        project.path(),
        "app/src/build.gradle.kts",
        "// documu: verify some-requirement\n",
    );

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .success();
}

// documu: verify verify-scan-targets-come-from-config
#[test]
fn rust_marker_outside_configured_kotlin_dirs_does_not_count() {
    let project = create_project_with_requirement_and_config("some-requirement", KOTLIN_APP_VERIFY);
    write_project_file(
        project.path(),
        "src/lib.rs",
        "// documu: verify some-requirement\n",
    );

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("some-requirement"));
}

// documu: verify verify-scan-targets-come-from-config
#[test]
fn marker_in_kotlin_string_template_does_not_count_as_reference() {
    let project = create_project_with_requirement_and_config("some-requirement", KOTLIN_APP_VERIFY);
    write_project_file(
        project.path(),
        "app/src/Receipt.kt",
        "val x = 1\nval s = \"${x} documu: verify some-requirement\"\n",
    );

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("some-requirement"));
}

// documu: verify verify-scan-targets-come-from-config
#[test]
fn marker_in_kotlin_raw_string_does_not_count_as_reference() {
    let project = create_project_with_requirement_and_config("some-requirement", KOTLIN_APP_VERIFY);
    write_project_file(
        project.path(),
        "app/src/Receipt.kt",
        "val s = \"\"\"a\"b // documu: verify some-requirement\"\"\"\n",
    );

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("some-requirement"));
}

// documu: verify verify-check-is-skipped-without-scan-targets
#[test]
fn check_without_verify_config_skips_verify_reference_validation() {
    let project = create_project_with_requirement_and_config("some-requirement", NO_VERIFY);

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .success();
}

// documu: verify verify-check-is-skipped-without-scan-targets
#[test]
fn check_with_empty_verify_dirs_skips_verify_reference_validation() {
    let project = create_project_with_requirement_and_config(
        "some-requirement",
        "version: 1\ndocs_dir: docs\nverify:\n  rust:\n    dirs: []\n",
    );

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .success();
}

// documu: verify missing-verify-dir-is-error
#[test]
fn missing_verify_dir_is_an_error_naming_the_dir() {
    let project = create_project_with_requirement_and_config(
        "some-requirement",
        "version: 1\ndocs_dir: docs\nverify:\n  rust:\n    dirs: [src, missing-dir]\n",
    );
    write_project_file(
        project.path(),
        "src/main.rs",
        "// documu: verify some-requirement\nfn main() {}\n",
    );

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("missing-dir"));
}

// documu: verify unsupported-verify-language-is-error
#[test]
fn unsupported_verify_language_is_an_error_naming_the_language() {
    let project = create_project_with_requirement_and_config(
        "some-requirement",
        "version: 1\ndocs_dir: docs\nverify:\n  python:\n    dirs: [src]\n",
    );
    write_project_file(
        project.path(),
        "src/main.py",
        "# documu: verify some-requirement\n",
    );

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("python"));
}

// documu: verify unknown-requirement-reference-is-error
#[test]
fn verify_reference_to_unknown_requirement_is_an_error_naming_the_id() {
    let project = create_project_with_requirement_and_config("some-requirement", RUST_SRC_VERIFY);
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
    let project = create_project_with_requirement_and_config("some-requirement", RUST_SRC_VERIFY);
    write_project_file(project.path(), "src/main.rs", "fn main() {}\n");

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("some-requirement"));
}
