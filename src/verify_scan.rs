use crate::config::VerifyTarget;
use crate::diagnostic::Diagnostic;
use crate::error::Result;
use ast_grep_core::Node;
use ast_grep_core::source::Doc;
use ast_grep_language::{LanguageExt, SupportLang};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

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

    fn support_lang(&self) -> SupportLang {
        match self {
            Self::Rust => SupportLang::Rust,
            Self::Kotlin => SupportLang::Kotlin,
        }
    }

    fn function_kind(&self) -> &'static str {
        match self {
            Self::Rust => "function_item",
            Self::Kotlin => "function_declaration",
        }
    }
}

pub struct FunctionDefinition {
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
) -> Result<Vec<FunctionDefinition>> {
    let mut tests = Vec::new();
    for (key, target) in verify {
        let Some(language) = Language::from_key(key) else {
            continue;
        };
        for dir_name in &target.dirs {
            let dir = project_dir.join(dir_name);
            if dir.is_dir() {
                for path in source_files(&dir, &language)? {
                    tests.extend(tests_in_file(&path).into_iter().map(|mut test| {
                        test.path = normalize_path(&test.path);
                        test
                    }));
                }
            }
        }
    }
    tests.sort_by(|a, b| (&a.path, a.line, &a.name).cmp(&(&b.path, b.line, &b.name)));
    tests.dedup_by(|a, b| a.path == b.path && a.line == b.line && a.name == b.name);
    Ok(tests)
}

pub fn tests_in_file(path: &Path) -> Vec<FunctionDefinition> {
    functions_in_file(path)
        .into_iter()
        .filter(|function| function.is_test)
        .collect()
}

pub fn functions_in_file(path: &Path) -> Vec<FunctionDefinition> {
    let Some(language) = Language::from_path(path) else {
        return Vec::new();
    };
    let Ok(source) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let grep = language.support_lang().ast_grep(source.as_str());
    let mut functions = Vec::new();
    for node in grep.root().dfs() {
        if node.kind() != language.function_kind() {
            continue;
        }
        let Some(name) = function_name(&node, language) else {
            continue;
        };
        functions.push(FunctionDefinition {
            name,
            path: path.to_path_buf(),
            line: node.start_pos().line() + 1,
            is_test: is_test(&node, language),
        });
    }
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

fn function_name<D: Doc>(function: &Node<D>, language: Language) -> Option<String> {
    let name = match language {
        Language::Rust => function.field("name").map(|node| node.text()),
        Language::Kotlin => function
            .children()
            .find(|child| child.kind() == "simple_identifier")
            .map(|node| node.text()),
    }?;
    Some(name.trim_matches('`').to_string())
}

fn is_test<D: Doc>(function: &Node<D>, language: Language) -> bool {
    match language {
        Language::Rust => has_test_attribute(function),
        Language::Kotlin => has_test_annotation(function),
    }
}

fn has_test_attribute<D: Doc>(function: &Node<D>) -> bool {
    for sibling in function.prev_all() {
        if sibling.kind() != "attribute_item" {
            break;
        }
        let text = sibling.text();
        let inner = text.trim_start_matches('#').trim_start_matches('[').trim();
        let path_end = inner.find(['(', ' ', ']']).unwrap_or(inner.len());
        let path = &inner[..path_end];
        if path == "test" || path.ends_with("::test") || path == "rstest" {
            return true;
        }
    }
    false
}

fn has_test_annotation<D: Doc>(function: &Node<D>) -> bool {
    for child in function.children() {
        if child.kind() != "modifiers" {
            continue;
        }
        for modifier in child.children() {
            if modifier.kind() == "annotation" {
                let text = modifier.text();
                let name = text
                    .trim_start_matches('@')
                    .split(|c: char| c == '(' || c.is_whitespace())
                    .next()
                    .unwrap_or("")
                    .rsplit('.')
                    .next()
                    .unwrap_or("");
                if name.ends_with("Test") {
                    return true;
                }
            }
        }
    }
    false
}

pub fn normalize_path(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::ParentDir
                if normalized
                    .components()
                    .next_back()
                    .is_some_and(|last| matches!(last, std::path::Component::Normal(_))) =>
            {
                normalized.pop();
            }
            _ => normalized.push(component),
        }
    }
    normalized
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

    #[test]
    fn dot_and_parent_segments_are_normalized() {
        assert_eq!(
            normalize_path(Path::new("/project/./tests/../tests/cli.rs")),
            PathBuf::from("/project/tests/cli.rs")
        );
    }
}
