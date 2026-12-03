use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

const VALID_PURPOSE: &str = r"version: 1
summary: sum
audience: aud
problem:
  failures:
    - fail
  root_cause: cause
  existing_limits:
    - approach: app
      limitation: lim
target:
  change: ch
  criteria:
    - crit
non_goals:
    - ng
";
const VALID_GLOSSARY: &str = r"version: 1
terms: []
";
const LEAF_GOAL: &str = r"version: 1
statement: leaf
refines:
  - purpose
responsibility: software
";

const RUST_TESTS_VERIFY: &str = r"version: 1
docs_dir: docs
verify:
  rust:
    dirs: [tests]
";

fn write_project_file(project: &Path, relative: &str, content: &str) {
    let path = project.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn requirement_yaml(verified_by: &str) -> String {
    format!(
        r"version: 1
statement: some requirement
realizes:
  - leaf-goal
fit_criterion:
  - given: something
    when: acting
    then: result
{verified_by}"
    )
}

fn create_project(verified_by: &str) -> TempDir {
    let project = TempDir::new().unwrap();
    write_project_file(project.path(), "documu.yml", RUST_TESTS_VERIFY);
    write_project_file(project.path(), "docs/purpose.yml", VALID_PURPOSE);
    write_project_file(project.path(), "docs/glossary.yml", VALID_GLOSSARY);
    write_project_file(project.path(), "docs/goals/leaf-goal.yml", LEAF_GOAL);
    write_project_file(
        project.path(),
        "docs/requirements/some-requirement.yml",
        &requirement_yaml(verified_by),
    );
    project
}

fn documu() -> Command {
    Command::cargo_bin("documu").unwrap()
}

fn assert_failure_with(project: &TempDir, expected: &str) {
    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains(expected));
}

const LISTED: &str = r"verified_by:
  - file: tests/cli.rs
    test: verifies_the_requirement
";

fn create_listed_project() -> TempDir {
    let project = create_project(LISTED);
    write_project_file(
        project.path(),
        "tests/cli.rs",
        "#[test]\nfn verifies_the_requirement() {}\n",
    );
    project
}

// documu: verify requirement-without-verification-test-is-error
#[test]
fn requirement_without_verified_by_is_reported() {
    let project = create_project("");

    assert_failure_with(&project, "requirement has no verification test");
}

// documu: verify verification-test-file-not-found-is-error
#[test]
fn missing_file_is_reported() {
    let project = create_project(LISTED);

    assert_failure_with(&project, "verification test file not found: tests/cli.rs");
}

// documu: verify verification-test-not-found-is-error
#[test]
fn missing_test_is_reported() {
    let project = create_project(LISTED);
    write_project_file(
        project.path(),
        "tests/cli.rs",
        "#[test]\nfn another_test() {}\n",
    );

    assert_failure_with(
        &project,
        "verification test not found in tests/cli.rs: verifies_the_requirement",
    );
}

// documu: verify verification-test-not-found-is-error
#[test]
fn non_test_function_is_reported() {
    let project = create_project(LISTED);
    write_project_file(
        project.path(),
        "tests/cli.rs",
        "fn verifies_the_requirement() {}\n",
    );

    assert_failure_with(
        &project,
        "not a test in tests/cli.rs: verifies_the_requirement",
    );
}

// documu: verify verification-test-not-found-is-error
#[test]
fn duplicate_entry_is_reported() {
    let project = create_project(
        r"verified_by:
  - file: tests/cli.rs
    test: verifies_the_requirement
  - file: tests/cli.rs
    test: verifies_the_requirement
",
    );
    write_project_file(
        project.path(),
        "tests/cli.rs",
        "#[test]\nfn verifies_the_requirement() {}\n",
    );

    assert_failure_with(
        &project,
        "duplicate verification test in tests/cli.rs: verifies_the_requirement",
    );
}

// documu: verify verification-test-not-found-is-error
#[test]
fn listed_test_passes() {
    let project = create_listed_project();

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .success();
}

// documu: verify unlisted-test-is-error
#[test]
fn unlisted_test_is_reported() {
    let project = create_project(LISTED);
    write_project_file(
        project.path(),
        "tests/cli.rs",
        "#[test]\nfn verifies_the_requirement() {}\n#[test]\nfn orphan_test() {}\n",
    );

    assert_failure_with(
        &project,
        "test is not listed in any requirement: orphan_test",
    );
}

// documu: verify unlisted-test-is-error
#[test]
fn test_listed_in_another_requirement_is_not_orphan() {
    let project = create_project(LISTED);
    write_project_file(
        project.path(),
        "docs/requirements/another-requirement.yml",
        &requirement_yaml(
            r"verified_by:
  - file: tests/cli.rs
    test: shared_test
",
        ),
    );
    write_project_file(
        project.path(),
        "tests/cli.rs",
        "#[test]\nfn verifies_the_requirement() {}\n#[test]\nfn shared_test() {}\n",
    );

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .success();
}

// documu: verify verification-test-not-found-is-error
#[test]
fn kotlin_test_with_backquoted_name_is_found() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "documu.yml",
        "version: 1\ndocs_dir: docs\nverify:\n  kotlin:\n    dirs: [app/src/test]\n",
    );
    write_project_file(project.path(), "docs/purpose.yml", VALID_PURPOSE);
    write_project_file(project.path(), "docs/glossary.yml", VALID_GLOSSARY);
    write_project_file(project.path(), "docs/goals/leaf-goal.yml", LEAF_GOAL);
    write_project_file(
        project.path(),
        "docs/requirements/some-requirement.yml",
        &requirement_yaml(
            r"verified_by:
  - file: app/src/test/CliTest.kt
    test: verifies the requirement
",
        ),
    );
    write_project_file(
        project.path(),
        "app/src/test/CliTest.kt",
        "class CliTest {\n@Test\nfun `verifies the requirement`() {}\n}\n",
    );

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .success();
}

// documu: verify unsupported-verify-language-is-error
#[test]
fn unsupported_language_is_reported() {
    let project = create_listed_project();
    write_project_file(
        project.path(),
        "documu.yml",
        "version: 1\ndocs_dir: docs\nverify:\n  cobol:\n    dirs: [src]\n",
    );

    assert_failure_with(&project, "verify: unsupported language: cobol");
}

// documu: verify missing-verify-dir-is-error
#[test]
fn missing_scan_dir_is_reported() {
    let project = create_listed_project();
    write_project_file(
        project.path(),
        "documu.yml",
        "version: 1\ndocs_dir: docs\nverify:\n  rust:\n    dirs: [missing]\n",
    );

    assert_failure_with(&project, "verify: rust: dir does not exist: missing");
}

// documu: verify verify-check-is-skipped-without-scan-targets
#[test]
fn orphan_scan_is_skipped_without_scan_targets() {
    let project = create_project(LISTED);
    write_project_file(project.path(), "documu.yml", "version: 1\ndocs_dir: docs\n");
    write_project_file(
        project.path(),
        "tests/cli.rs",
        "#[test]\nfn verifies_the_requirement() {}\n#[test]\nfn orphan_test() {}\n",
    );

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .success();
}

#[test]
fn dot_prefixed_file_entry_does_not_false_positive_orphan() {
    let project = create_project(
        r"verified_by:
  - file: ./tests/cli.rs
    test: verifies_the_requirement
",
    );
    write_project_file(
        project.path(),
        "tests/cli.rs",
        "#[test]\nfn verifies_the_requirement() {}\n",
    );

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .success();
}
