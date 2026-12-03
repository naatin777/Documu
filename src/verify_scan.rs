use crate::config::VerifyTarget;
use crate::error::Result;
use crate::id::RequirementId;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use tree_sitter::{Language as Grammar, Node, Parser};

const MARKER_PREFIX: &str = "documu: verify";

enum Language {
    Rust,
    Kotlin,
}

impl Language {
    fn from_key(key: &str) -> Option<Self> {
        match key {
            "rust" => Some(Self::Rust),
            "kotlin" => Some(Self::Kotlin),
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

pub struct VerifyReference {
    pub requirement_id: RequirementId,
    pub path: PathBuf,
    pub line: usize,
}

pub fn scan_target_violations(
    project_dir: &Path,
    verify: &BTreeMap<String, VerifyTarget>,
) -> Vec<crate::violation::Violation> {
    let mut violations = Vec::new();
    for (key, target) in verify {
        if Language::from_key(key).is_none() {
            violations.push(crate::violation::Violation::UnsupportedVerifyLanguage {
                language: key.clone(),
            });
        }
        for dir in &target.dirs {
            if !project_dir.join(dir).is_dir() {
                violations.push(crate::violation::Violation::VerifyDirNotFound {
                    language: key.clone(),
                    dir: dir.clone(),
                });
            }
        }
    }
    violations
}

pub fn has_scan_targets(verify: &BTreeMap<String, VerifyTarget>) -> bool {
    verify
        .iter()
        .any(|(key, target)| Language::from_key(key).is_some() && !target.dirs.is_empty())
}

pub fn scan_project(
    project_dir: &Path,
    verify: &BTreeMap<String, VerifyTarget>,
) -> Result<Vec<VerifyReference>> {
    let mut references = Vec::new();
    for (key, target) in verify {
        let Some(language) = Language::from_key(key) else {
            continue;
        };
        for dir_name in &target.dirs {
            let dir = project_dir.join(dir_name);
            if dir.is_dir() {
                for path in source_files(&dir, &language)? {
                    scan_file(&path, &language, &mut references);
                }
            }
        }
    }
    references.sort_by(|a, b| {
        (&a.path, a.line, &a.requirement_id).cmp(&(&b.path, b.line, &b.requirement_id))
    });
    Ok(references)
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

fn scan_file(path: &Path, language: &Language, references: &mut Vec<VerifyReference>) {
    let Ok(source) = fs::read(path) else {
        return;
    };
    let mut parser = Parser::new();
    if parser.set_language(&language.grammar()).is_err() {
        return;
    }
    let Some(tree) = parser.parse(&source, None) else {
        return;
    };
    collect_comment_references(tree.root_node(), &source, path, references);
}

fn collect_comment_references(
    node: Node,
    source: &[u8],
    path: &Path,
    references: &mut Vec<VerifyReference>,
) {
    let is_comment = node.kind() == "line_comment" || node.kind() == "block_comment";
    if is_comment && let Ok(text) = node.utf8_text(source) {
        for id in extract_marker_ids(text) {
            references.push(VerifyReference {
                requirement_id: id,
                path: path.to_path_buf(),
                line: node.start_position().row + 1,
            });
        }
    }
    for child in node.children(&mut node.walk()) {
        collect_comment_references(child, source, path, references);
    }
}

fn extract_marker_ids(comment_text: &str) -> Vec<RequirementId> {
    let mut ids = Vec::new();
    let mut rest = comment_text;
    while let Some(index) = rest.find(MARKER_PREFIX) {
        rest = &rest[index + MARKER_PREFIX.len()..];
        let token_start = rest.len() - rest.trim_start().len();
        let token: String = rest[token_start..]
            .chars()
            .take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
            .collect();
        if let Some(id) = RequirementId::parse(&token) {
            ids.push(id);
        }
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids_in(comment: &str) -> Vec<String> {
        extract_marker_ids(comment)
            .iter()
            .map(|id| id.as_str().to_string())
            .collect()
    }

    #[test]
    fn extracts_id_after_marker() {
        assert_eq!(
            ids_in("// documu: verify some-requirement"),
            vec!["some-requirement"]
        );
    }

    #[test]
    fn ignores_text_before_marker() {
        assert_eq!(
            ids_in("// why: because. documu: verify some-requirement"),
            vec!["some-requirement"]
        );
    }

    #[test]
    fn trailing_text_does_not_extend_id() {
        assert_eq!(
            ids_in("// documu: verify some-requirement, and more"),
            vec!["some-requirement"]
        );
    }

    #[test]
    fn missing_id_yields_nothing() {
        assert!(ids_in("// documu: verify").is_empty());
        assert!(ids_in("// documu: verify ").is_empty());
    }

    #[test]
    fn uppercase_id_is_not_extracted() {
        assert!(ids_in("// documu: verify Some-Requirement").is_empty());
    }

    #[test]
    fn multiple_markers_in_one_comment() {
        assert_eq!(
            ids_in("// documu: verify first-requirement documu: verify second-requirement"),
            vec!["first-requirement", "second-requirement"]
        );
    }

    #[test]
    fn unrelated_comments_yield_nothing() {
        assert!(ids_in("// just a comment").is_empty());
        assert!(ids_in("// documu: implement some-requirement").is_empty());
    }
}
