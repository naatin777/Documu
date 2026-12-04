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
fn names_prints_public_names_qualified_by_module_path_in_sorted_order() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "src/main.rs",
        "pub fn start() {}\nfn main() {}\n",
    );
    write_project_file(
        project.path(),
        "src/skills.rs",
        "pub struct BundledSkill;\npub fn install() {}\nfn hidden() {}\n",
    );
    write_project_file(
        project.path(),
        "src/check/mod.rs",
        "pub mod schema;\npub fn run() {}\n",
    );
    write_project_file(project.path(), "src/check/schema.rs", "pub fn load() {}\n");

    documu()
        .arg("names")
        .current_dir(project.path())
        .assert()
        .success()
        .stdout("check::run\ncheck::schema\ncheck::schema::load\nskills::BundledSkill\nskills::install\nstart\n");
}

#[test]
fn names_all_includes_private_names() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "src/skills.rs",
        "pub fn install() {}\nfn hidden() {}\n",
    );

    documu()
        .args(["names", "--all"])
        .current_dir(project.path())
        .assert()
        .success()
        .stdout("skills::hidden\nskills::install\n");
}

#[test]
fn names_prints_each_kind_of_item_without_variants_or_fields() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "src/skills.rs",
        "pub const SKILLS_DIR: &str = \".agents/skills\";\npub static COUNT: usize = 0;\npub type Paths = Vec<String>;\npub enum SkillsCommand {\n    Install,\n    Update,\n}\npub struct BundledSkill {\n    pub name: String,\n}\npub trait Install {\n    fn install(&self);\n}\n",
    );

    documu()
        .arg("names")
        .current_dir(project.path())
        .assert()
        .success()
        .stdout("skills::BundledSkill\nskills::COUNT\nskills::Install\nskills::Install::install\nskills::Paths\nskills::SKILLS_DIR\nskills::SkillsCommand\n");
}

#[test]
fn names_qualifies_methods_by_their_type_including_trait_implementations() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "src/skills.rs",
        "use std::fmt;\n\npub struct BundledSkill;\n\nimpl BundledSkill {\n    pub fn new() -> Self { BundledSkill }\n    fn helper(&self) {}\n}\n\nimpl fmt::Display for BundledSkill {\n    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, \"skill\") }\n}\n",
    );

    documu()
        .arg("names")
        .current_dir(project.path())
        .assert()
        .success()
        .stdout("skills::BundledSkill\nskills::BundledSkill::fmt\nskills::BundledSkill::new\n");
}

#[test]
fn names_qualifies_items_in_inline_modules() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "src/skills.rs",
        "pub mod inner {\n    pub fn deep() {}\n}\n",
    );

    documu()
        .arg("names")
        .current_dir(project.path())
        .assert()
        .success()
        .stdout("skills::inner\nskills::inner::deep\n");
}

#[test]
fn names_excludes_tests_directory_and_cfg_test_modules_even_with_all() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "src/skills.rs",
        "pub fn install() {}\n\n#[cfg(test)]\nmod tests {\n    pub fn fixture() {}\n\n    #[test]\n    fn installs() {}\n}\n",
    );
    write_project_file(project.path(), "tests/cli.rs", "pub fn documu() {}\n");

    documu()
        .args(["names", "--all"])
        .current_dir(project.path())
        .assert()
        .success()
        .stdout("skills::install\n");
}

#[test]
fn names_reads_only_the_given_paths_without_duplicates() {
    let project = TempDir::new().unwrap();
    write_project_file(project.path(), "src/skills.rs", "pub fn install() {}\n");
    write_project_file(project.path(), "src/check.rs", "pub fn run() {}\n");

    documu()
        .args(["names", "src/skills.rs", "src/skills.rs"])
        .current_dir(project.path())
        .assert()
        .success()
        .stdout("skills::install\n");
}

#[test]
fn names_respects_gitignore_without_a_git_repository() {
    let project = TempDir::new().unwrap();
    write_project_file(project.path(), ".gitignore", "src/generated.rs\n");
    write_project_file(
        project.path(),
        "src/generated.rs",
        "pub fn generated() {}\n",
    );
    write_project_file(project.path(), "src/skills.rs", "pub fn install() {}\n");

    documu()
        .arg("names")
        .current_dir(project.path())
        .assert()
        .success()
        .stdout("skills::install\n");
}

#[test]
fn names_reports_a_missing_path_as_an_error() {
    let project = TempDir::new().unwrap();

    documu()
        .args(["names", "src/missing.rs"])
        .current_dir(project.path())
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("error:"))
        .stderr(predicate::str::contains("No such file or directory"));
}
