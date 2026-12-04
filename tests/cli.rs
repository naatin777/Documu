use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

const VALID_PURPOSE: &str = "version: 1\nsummary: sum\naudience: aud\nproblem:\n  failures:\n    - fail\n  root_cause: cause\n  existing_limits:\n    - approach: app\n      limitation: lim\ntarget:\n  change: ch\n  criteria:\n    - crit\nnon_goals:\n    - ng\n";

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
    project
}

fn documu() -> Command {
    Command::cargo_bin("documu").unwrap()
}

#[test]
fn check_exits_zero_when_all_documents_are_valid() {
    let project = create_valid_project();

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .success();
}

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

#[test]
fn schema_purpose_stdout_matches_the_schema_file() {
    let expected = fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schemas/purpose.schema.yaml"
    ))
    .unwrap();

    let assert = documu().args(["schema", "purpose"]).assert().success();
    assert_eq!(assert.get_output().stdout, expected);
}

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

#[test]
fn init_does_not_create_glossary_yml() {
    let project = TempDir::new().unwrap();

    documu()
        .arg("init")
        .current_dir(project.path())
        .assert()
        .success();

    assert!(project.path().join("docs/purpose.yml").exists());
    assert!(!project.path().join("docs/glossary.yml").exists());
}

#[test]
fn check_passes_even_when_a_glossary_file_is_present() {
    let project = create_valid_project();
    write_project_file(
        project.path(),
        "docs/glossary.yml",
        "not a valid glossary
",
    );

    documu()
        .arg("check")
        .current_dir(project.path())
        .assert()
        .success();
}

#[test]
fn schema_glossary_is_not_a_subcommand() {
    documu().args(["schema", "glossary"]).assert().failure();
}

#[test]
fn outline_prints_public_declarations() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "src/lib.rs",
        "pub fn greet(name: &str) -> String { name.into() }\nfn secret() {}\n",
    );

    documu()
        .arg("outline")
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("// src/lib.rs"))
        .stdout(predicate::str::contains(
            "pub fn greet(name: &str) -> String",
        ))
        .stdout(predicate::str::contains("fn secret()").not());

    documu()
        .args(["outline", "--all"])
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("fn secret()"));
}

#[test]
fn outline_prints_typescript_exports() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "src/auth.ts",
        "export type UserId = string;\nexport function login(id: UserId): boolean { return true; }\nfunction helper() {}\n",
    );

    documu()
        .arg("outline")
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("// src/auth.ts"))
        .stdout(predicate::str::contains("export type UserId = string"))
        .stdout(predicate::str::contains(
            "export function login(id: UserId): boolean",
        ))
        .stdout(predicate::str::contains("function helper()").not());

    documu()
        .args(["outline", "--all"])
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("function helper()"));
}

#[test]
fn outline_prints_go_exports() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "pkg/auth/auth.go",
        "package auth\n\ntype UserID string\nfunc Login(id UserID) bool { return true }\nfunc helper() {}\n",
    );

    documu()
        .arg("outline")
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("// pkg/auth/auth.go"))
        .stdout(predicate::str::contains("type UserID string"))
        .stdout(predicate::str::contains("func Login(id UserID) bool"))
        .stdout(predicate::str::contains("func helper()").not());

    documu()
        .args(["outline", "--all"])
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("func helper()"));
}

#[test]
fn outline_prints_python_declarations() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "app/auth.py",
        "class AuthService:\n    def login(self, user_id: str) -> bool:\n        return True\n\ndef _helper() -> None:\n    pass\n",
    );

    documu()
        .arg("outline")
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("// app/auth.py"))
        .stdout(predicate::str::contains("class AuthService {"))
        .stdout(predicate::str::contains(
            "def login(self, user_id: str) -> bool",
        ))
        .stdout(predicate::str::contains("def _helper()").not());

    documu()
        .args(["outline", "--all"])
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("def _helper() -> None"));
}

#[test]
fn outline_prints_kotlin_declarations() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "src/Auth.kt",
        "class AuthService {\n    fun login(id: String): Boolean = true\n    private fun secret(): Boolean = false\n}\n",
    );

    documu()
        .arg("outline")
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("// src/Auth.kt"))
        .stdout(predicate::str::contains("class AuthService {"))
        .stdout(predicate::str::contains("fun login(id: String): Boolean"))
        .stdout(predicate::str::contains("private fun secret()").not());

    documu()
        .args(["outline", "--all"])
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("private fun secret(): Boolean"));
}

#[test]
fn outline_prints_swift_declarations() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "Sources/Auth.swift",
        "public struct AuthService {\n    public func login(id: String) -> Bool { true }\n    private func secret() -> Bool { false }\n}\n",
    );

    documu()
        .arg("outline")
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("// Sources/Auth.swift"))
        .stdout(predicate::str::contains("public struct AuthService {"))
        .stdout(predicate::str::contains(
            "public func login(id: String) -> Bool",
        ))
        .stdout(predicate::str::contains("private func secret()").not());

    documu()
        .args(["outline", "--all"])
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("private func secret() -> Bool"));
}
