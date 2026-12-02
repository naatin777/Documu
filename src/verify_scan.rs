use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use tree_sitter::{Node, Parser};

const MARKER_PREFIX: &str = "documu: verify";
const SCAN_DIR_NAMES: [&str; 2] = ["src", "tests"];

pub struct VerifyReference {
    pub requirement_id: String,
    pub path: PathBuf,
    pub line: usize,
}

pub fn scan_project(project_dir: &Path) -> io::Result<Vec<VerifyReference>> {
    let mut references = Vec::new();
    for dir_name in SCAN_DIR_NAMES {
        let dir = project_dir.join(dir_name);
        if dir.is_dir() {
            for path in rust_files(&dir)? {
                scan_file(&path, &mut references);
            }
        }
    }
    references.sort_by(|a, b| {
        (&a.path, a.line, &a.requirement_id).cmp(&(&b.path, b.line, &b.requirement_id))
    });
    Ok(references)
}

fn rust_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    collect_rust_files(dir, &mut paths)?;
    paths.sort();
    Ok(paths)
}

fn collect_rust_files(dir: &Path, paths: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_rust_files(&path, paths)?;
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            paths.push(path);
        }
    }
    Ok(())
}

fn scan_file(path: &Path, references: &mut Vec<VerifyReference>) {
    let Ok(source) = fs::read(path) else {
        return;
    };
    let mut parser = Parser::new();
    if parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .is_err()
    {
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

fn extract_marker_ids(comment_text: &str) -> Vec<String> {
    let mut ids = Vec::new();
    let mut rest = comment_text;
    while let Some(index) = rest.find(MARKER_PREFIX) {
        rest = &rest[index + MARKER_PREFIX.len()..];
        let token_start = rest.len() - rest.trim_start().len();
        let token: String = rest[token_start..]
            .chars()
            .take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
            .collect();
        if crate::check::is_valid_document_id(&token) {
            ids.push(token);
        }
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids_in(comment: &str) -> Vec<String> {
        extract_marker_ids(comment)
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
