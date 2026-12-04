mod color;
mod files;
mod format;
mod go;
mod highlight;
mod kotlin;
mod python;
mod rust;
mod signature;
mod swift;
mod typescript;

pub use color::ColorMode;

pub(crate) use files::{SourceFile, collect_source_files};
pub(crate) use rust::{RustItem, RustItemKind, parse};

use crate::error::Result;
use ast_grep_core::Node;
use ast_grep_core::source::Doc;
use signature::Signature;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use typescript::TypeScriptDialect;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutlineScope {
    Public,
    All,
}

#[derive(Debug, Eq, PartialEq)]
pub struct Declaration {
    pub signature: signature::Signature,
    pub members: Vec<Declaration>,
}

impl Declaration {
    pub(super) fn new(signature: impl Into<Signature>) -> Self {
        Self {
            signature: signature.into(),
            members: Vec::new(),
        }
    }

    pub(super) fn with_members(signature: impl Into<Signature>, members: Vec<Declaration>) -> Self {
        let signature = signature.into();
        if members.is_empty() {
            Self::new(signature.with_suffix(" {}"))
        } else {
            Self { signature, members }
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct FileOutline {
    pub path: PathBuf,
    pub declarations: Vec<Declaration>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) enum SourceLanguage {
    Go,
    Kotlin,
    Python,
    Rust,
    Swift,
    TypeScript,
    Tsx,
}

impl SourceLanguage {
    pub(super) fn from_path(path: &Path) -> Option<Self> {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some("go") => Some(Self::Go),
            Some("kt" | "kts") => Some(Self::Kotlin),
            Some("py" | "pyi") => Some(Self::Python),
            Some("rs") => Some(Self::Rust),
            Some("swift") => Some(Self::Swift),
            Some("ts" | "mts" | "cts") => Some(Self::TypeScript),
            Some("tsx") => Some(Self::Tsx),
            _ => None,
        }
    }

    fn extract(self, source: &str, scope: OutlineScope) -> Vec<Declaration> {
        match self {
            Self::Go => go::extract(source, scope),
            Self::Kotlin => kotlin::extract(source, scope),
            Self::Python => python::extract(source, scope),
            Self::Rust => rust::extract(source, scope),
            Self::Swift => swift::extract(source, scope),
            Self::TypeScript => typescript::extract(source, scope, TypeScriptDialect::TypeScript),
            Self::Tsx => typescript::extract(source, scope, TypeScriptDialect::Tsx),
        }
    }
}

pub(super) fn header_before_body<D: Doc>(node: &Node<D>, source: &str) -> String {
    let header = match node.field("body") {
        Some(body) => &source[node.range().start..body.range().start],
        None => &source[node.range()],
    };
    format::normalize_declaration(header)
}

pub fn run(paths: &[PathBuf], scope: OutlineScope, color: ColorMode) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    let targets = if paths.is_empty() {
        vec![project_dir.clone()]
    } else {
        paths.to_vec()
    };
    let render_style = color.resolve_for_stdout();
    let outlines = collect(
        &project_dir,
        &targets,
        scope,
        render_style == color::RenderStyle::Ansi,
    )?;
    let text = format::render_text(&outlines, render_style);
    io::stdout().lock().write_all(text.as_bytes())?;
    Ok(())
}

fn collect(
    project_dir: &Path,
    paths: &[PathBuf],
    scope: OutlineScope,
    include_highlighting: bool,
) -> Result<Vec<FileOutline>> {
    let source_files = files::collect_source_files(project_dir, paths)?;
    let mut outlines = Vec::new();
    for file in source_files {
        if let Some(outline) = read_file_outline(&file, project_dir, scope, include_highlighting)? {
            outlines.push(outline);
        }
    }
    Ok(outlines)
}

fn read_file_outline(
    file: &files::SourceFile,
    project_dir: &Path,
    scope: OutlineScope,
    include_highlighting: bool,
) -> Result<Option<FileOutline>> {
    let source = fs::read_to_string(&file.path)?;
    Ok(build_file_outline(
        file,
        &source,
        project_dir,
        scope,
        include_highlighting,
    ))
}

fn build_file_outline(
    file: &files::SourceFile,
    source: &str,
    project_dir: &Path,
    scope: OutlineScope,
    include_highlighting: bool,
) -> Option<FileOutline> {
    let mut declarations = file.language.extract(source, scope);
    if include_highlighting {
        highlight::highlight_declarations(&mut declarations, source, file.language);
    }
    if declarations.is_empty() {
        return None;
    }
    Some(FileOutline {
        path: path_for_display(&file.path, project_dir),
        declarations,
    })
}

fn path_for_display(path: &Path, project_dir: &Path) -> PathBuf {
    path.strip_prefix(project_dir).unwrap_or(path).to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_outlines_respecting_gitignore() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src");
        let target = dir.path().join("target");
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(&target).unwrap();
        fs::write(dir.path().join(".gitignore"), "target/\n").unwrap();
        fs::write(
            src.join("lib.rs"),
            "pub fn greet(name: &str) -> String { name.into() }\n",
        )
        .unwrap();
        fs::write(
            src.join("app.ts"),
            "export function greet(name: string): string { return name; }\n",
        )
        .unwrap();
        fs::write(
            src.join("greet.go"),
            "package greet\n\nfunc Greet(name string) string { return name }\n",
        )
        .unwrap();
        fs::write(
            src.join("greet.py"),
            "def greet(name: str) -> str:\n    return name\n",
        )
        .unwrap();
        fs::write(
            src.join("greet.kt"),
            "fun greet(name: String): String = name\n",
        )
        .unwrap();
        fs::write(
            src.join("greet.swift"),
            "public func greet(name: String) -> String { name }\n",
        )
        .unwrap();
        fs::write(target.join("gen.rs"), "pub fn ignored() {}\n").unwrap();

        let outlines = collect(
            dir.path(),
            &[dir.path().to_path_buf()],
            OutlineScope::Public,
            false,
        )
        .unwrap();

        assert_eq!(outlines.len(), 6);
        assert_eq!(outlines[0].path, PathBuf::from("src/app.ts"));
        assert_eq!(
            outlines[0].declarations,
            vec![Declaration::new(
                "export function greet(name: string): string"
            )]
        );
        assert_eq!(outlines[1].path, PathBuf::from("src/greet.go"));
        assert_eq!(
            outlines[1].declarations,
            vec![Declaration::new("func Greet(name string) string")]
        );
        assert_eq!(outlines[2].path, PathBuf::from("src/greet.kt"));
        assert_eq!(
            outlines[2].declarations,
            vec![Declaration::new("fun greet(name: String): String")]
        );
        assert_eq!(outlines[3].path, PathBuf::from("src/greet.py"));
        assert_eq!(
            outlines[3].declarations,
            vec![Declaration::new("def greet(name: str) -> str")]
        );
        assert_eq!(outlines[4].path, PathBuf::from("src/greet.swift"));
        assert_eq!(
            outlines[4].declarations,
            vec![Declaration::new(
                "public func greet(name: String) -> String"
            )]
        );
        assert_eq!(outlines[5].path, PathBuf::from("src/lib.rs"));
        assert_eq!(
            outlines[5].declarations,
            vec![Declaration::new("pub fn greet(name: &str) -> String")]
        );
    }
}
