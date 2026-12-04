use assert_cmd::Command;
use indoc::indoc;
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
        indoc! {r#"
            pub fn start() {}
            fn main() {}
        "#},
    );
    write_project_file(
        project.path(),
        "src/skills.rs",
        indoc! {r#"
            pub struct BundledSkill;
            pub fn install() {}
            fn hidden() {}
        "#},
    );
    write_project_file(
        project.path(),
        "src/check/mod.rs",
        indoc! {r#"
            pub mod schema;
            pub fn run() {}
        "#},
    );
    write_project_file(project.path(), "src/check/schema.rs", "pub fn load() {}\n");

    documu()
        .arg("names")
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(indoc! {r#"
            check::run
            check::schema
            check::schema::load
            skills::BundledSkill
            skills::install
            start
        "#});
}

#[test]
fn names_all_includes_private_names() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "src/skills.rs",
        indoc! {r#"
            pub fn install() {}
            fn hidden() {}
        "#},
    );

    documu()
        .args(["names", "--all"])
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(indoc! {r#"
            skills::hidden
            skills::install
        "#});
}

#[test]
fn names_prints_each_kind_of_item_without_variants_or_fields() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "src/skills.rs",
        indoc! {r#"
            pub const SKILLS_DIR: &str = ".agents/skills";
            pub static COUNT: usize = 0;
            pub type Paths = Vec<String>;
            pub enum SkillsCommand {
                Install,
                Update,
            }
            pub struct BundledSkill {
                pub name: String,
            }
            pub trait Install {
                fn install(&self);
            }
        "#},
    );

    documu()
        .arg("names")
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(indoc! {r#"
            skills::BundledSkill
            skills::COUNT
            skills::Install
            skills::Install::install
            skills::Paths
            skills::SKILLS_DIR
            skills::SkillsCommand
        "#});
}

#[test]
fn names_qualifies_methods_by_their_type_including_trait_implementations() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "src/skills.rs",
        indoc! {r#"
            use std::fmt;

            pub struct BundledSkill;

            impl BundledSkill {
                pub fn new() -> Self { BundledSkill }
                fn helper(&self) {}
            }

            impl fmt::Display for BundledSkill {
                fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "skill") }
            }
        "#},
    );

    documu()
        .arg("names")
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(indoc! {r#"
            skills::BundledSkill
            skills::BundledSkill::fmt
            skills::BundledSkill::new
        "#});
}

#[test]
fn names_qualifies_items_in_inline_modules() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "src/skills.rs",
        indoc! {r#"
            pub mod inner {
                pub fn deep() {}
            }
        "#},
    );

    documu()
        .arg("names")
        .current_dir(project.path())
        .assert()
        .success()
        .stdout(indoc! {r#"
            skills::inner
            skills::inner::deep
        "#});
}

#[test]
fn names_excludes_tests_directory_and_cfg_test_modules_even_with_all() {
    let project = TempDir::new().unwrap();
    write_project_file(
        project.path(),
        "src/skills.rs",
        indoc! {r#"
            pub fn install() {}

            #[cfg(test)]
            mod tests {
                pub fn fixture() {}

                #[test]
                fn installs() {}
            }
        "#},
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
