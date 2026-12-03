use crate::config::VerifyTarget;
use crate::diagnostic::Diagnostic;
use crate::error::Result;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use tree_sitter::{Language as Grammar, Node, Parser};

#[derive(Clone, Copy)]
pub enum Language {
    Rust,
    Kotlin,
}

impl Language {
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "rust" => Some(Self::Rust),
            "kotlin" => Some(Self::Kotlin),
            _ => None,
        }
    }

    pub fn from_path(path: &Path) -> Option<Self> {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some("rs") => Some(Self::Rust),
            Some("kt" | "kts") => Some(Self::Kotlin),
            _ => None,
        }
    }

    fn extensions(&self) -> &'static [&'static str] {
        match self {
            Self::Rust => &["rs"],
            Self::Kotlin => &["kt", "kts"],
        }
    }

    fn grammar(&self) -> Grammar {
        match self {
            Self::Rust => tree_sitter_rust::LANGUAGE.into(),
            Self::Kotlin => tree_sitter_kotlin_ng::LANGUAGE.into(),
        }
    }
}

pub struct TestDefinition {
    pub name: String,
    pub path: PathBuf,
    pub line: usize,
    pub is_test: bool,
}

pub fn scan_target_diagnostics(
    project_dir: &Path,
    verify: &BTreeMap<String, VerifyTarget>,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for (key, target) in verify {
        if Language::from_key(key).is_none() {
            diagnostics.push(Diagnostic::UnsupportedVerifyLanguage {
                language: key.clone(),
            });
        }
        for dir in &target.dirs {
            if !project_dir.join(dir).is_dir() {
                diagnostics.push(Diagnostic::VerifyDirNotFound {
                    language: key.clone(),
                    dir: dir.clone(),
                });
            }
        }
    }
    diagnostics
}

pub fn has_scan_targets(verify: &BTreeMap<String, VerifyTarget>) -> bool {
    verify
        .iter()
        .any(|(key, target)| Language::from_key(key).is_some() && !target.dirs.is_empty())
}

pub fn scan_project_tests(
    project_dir: &Path,
    verify: &BTreeMap<String, VerifyTarget>,
) -> Result<Vec<TestDefinition>> {
    let mut tests = Vec::new();
    for (key, target) in verify {
        let Some(language) = Language::from_key(key) else {
            continue;
        };
        for dir_name in &target.dirs {
            let dir = project_dir.join(dir_name);
            if dir.is_dir() {
                for path in source_files(&dir, &language)? {
                    tests.extend(tests_in_file(&path));
                }
            }
        }
    }
    tests.sort_by(|a, b| (&a.path, a.line, &a.name).cmp(&(&b.path, b.line, &b.name)));
    Ok(tests)
}

pub fn tests_in_file(path: &Path) -> Vec<TestDefinition> {
    functions_in_file(path)
        .into_iter()
        .filter(|function| function.is_test)
        .collect()
}

pub fn functions_in_file(path: &Path) -> Vec<TestDefinition> {
    let Some(language) = Language::from_path(path) else {
        return Vec::new();
    };
    let Ok(source) = fs::read(path) else {
        return Vec::new();
    };
    let mut parser = Parser::new();
    if parser.set_language(&language.grammar()).is_err() {
        return Vec::new();
    };
    let Some(tree) = parser.parse(&source, None) else {
        return Vec::new();
    };
    let mut functions = Vec::new();
    collect_tests(tree.root_node(), &source, path, &language, &mut functions);
    functions
}

fn source_files(dir: &Path, language: &Language) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    collect_source_files(dir, language, &mut paths)?;
    paths.sort();
    Ok(paths)
}

fn collect_source_files(dir: &Path, language: &Language, paths: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_source_files(&path, language, paths)?;
        } else if path
            .extension()
            .is_some_and(|ext| language.extensions().iter().any(|known| ext == *known))
        {
            paths.push(path);
        }
    }
    Ok(())
}

fn collect_tests(
    node: Node,
    source: &[u8],
    path: &Path,
    language: &Language,
    tests: &mut Vec<TestDefinition>,
) {
    let is_function = match language {
        Language::Rust => node.kind() == "function_item",
        Language::Kotlin => node.kind() == "function_declaration",
    };
    if is_function && let Some(name_node) = node.child_by_field_name("name") {
        if let Ok(name) = name_node.utf8_text(source) {
            tests.push(TestDefinition {
                name: name.trim_matches('`').to_string(),
                path: path.to_path_buf(),
                line: node.start_position().row + 1,
                is_test: is_test(node, source, *language),
            });
        }
    }
    for child in node.children(&mut node.walk()) {
        collect_tests(child, source, path, language, tests);
    }
}

fn is_test(function: Node, source: &[u8], language: Language) -> bool {
    match language {
        Language::Rust => has_test_attribute(function, source),
        Language::Kotlin => has_test_annotation(function, source),
    }
}

fn has_test_attribute(function: Node, source: &[u8]) -> bool {
    let mut sibling = function.prev_named_sibling();
    while let Some(node) = sibling {
        if node.kind() != "attribute_item" {
            break;
        }
        if let Ok(text) = node.utf8_text(source) {
            let inner = text.trim_start_matches('#').trim_start_matches('[').trim();
            let path_end = inner
                .find(|c: char| c == '(' || c == ' ' || c == ']')
                .unwrap_or(inner.len());
            let path = &inner[..path_end];
            if path == "test" || path.ends_with("::test") || path == "rstest" {
                return true;
            }
        }
        sibling = node.prev_named_sibling();
    }
    false
}

fn has_test_annotation(function: Node, source: &[u8]) -> bool {
    let mut found = false;
    for child in function.children(&mut function.walk()) {
        if child.kind() != "modifiers" {
            continue;
        }
        for modifier in child.children(&mut child.walk()) {
            if modifier.kind() == "annotation"
                && let Ok(text) = modifier.utf8_text(source)
            {
                let name = text
                    .trim_start_matches('@')
                    .split(|c: char| c == '(' || c.is_whitespace())
                    .next()
                    .unwrap_or("")
                    .rsplit('.')
                    .next()
                    .unwrap_or("");
                if name.ends_with("Test") {
                    found = true;
                }
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tests_in_source(source: &str, file_name: &str) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(file_name);
        fs::write(&path, source).unwrap();
        tests_in_file(&path)
            .iter()
            .map(|test| test.name.clone())
            .collect()
    }

    #[test]
    fn rust_test_function_is_extracted() {
        let tests = tests_in_source("#[test]\nfn my_test() {}\n", "a.rs");

        assert_eq!(tests, vec!["my_test"]);
    }

    #[test]
    fn rust_plain_function_is_not_extracted() {
        let tests = tests_in_source("fn helper() {}\n", "a.rs");

        assert!(tests.is_empty());
    }

    #[test]
    fn rust_tokio_test_is_extracted() {
        let tests = tests_in_source("#[tokio::test]\nasync fn my_test() {}\n", "a.rs");

        assert_eq!(tests, vec!["my_test"]);
    }

    #[test]
    fn rust_test_in_mod_is_extracted() {
        let tests = tests_in_source("mod tests {\n#[test]\nfn nested() {}\n}\n", "a.rs");

        assert_eq!(tests, vec!["nested"]);
    }

    #[test]
    fn rust_should_panic_test_is_extracted() {
        let tests = tests_in_source("#[test]\n#[should_panic]\nfn panics() {}\n", "a.rs");

        assert_eq!(tests, vec!["panics"]);
    }

    #[test]
    fn rust_rstest_is_extracted() {
        let tests = tests_in_source("#[rstest]\nfn parameterized() {}\n", "a.rs");

        assert_eq!(tests, vec!["parameterized"]);
    }

    #[test]
    fn kotlin_test_function_is_extracted() {
        let tests = tests_in_source("class T {\n@Test\nfun `does something`() {}\n}\n", "a.kt");

        assert_eq!(tests, vec!["does something"]);
    }

    #[test]
    fn kotlin_plain_function_is_not_extracted() {
        let tests = tests_in_source("fun helper() {}\n", "a.kt");

        assert!(tests.is_empty());
    }
}
