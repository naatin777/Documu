mod files;
mod format;
mod rust;
mod typescript;

use crate::error::Result;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use typescript::TypeScriptDialect;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutlineScope {
    Public,
    All,
}

pub struct FileOutline {
    pub path: PathBuf,
    pub declarations: Vec<String>,
}

pub fn run(paths: &[PathBuf], scope: OutlineScope) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    let targets = if paths.is_empty() {
        vec![project_dir.clone()]
    } else {
        paths.to_vec()
    };
    let outlines = collect(&project_dir, &targets, scope)?;
    let text = format::render_text(&outlines);
    io::stdout().lock().write_all(text.as_bytes())?;
    Ok(())
}

pub fn collect(
    project_dir: &Path,
    paths: &[PathBuf],
    scope: OutlineScope,
) -> Result<Vec<FileOutline>> {
    let source_files = files::collect_source_files(project_dir, paths)?;
    let mut outlines = Vec::new();
    for file in source_files {
        let declarations = extract_file(&file, scope)?;
        if declarations.is_empty() {
            continue;
        }
        let display_path = file
            .strip_prefix(project_dir)
            .unwrap_or(&file)
            .to_path_buf();
        outlines.push(FileOutline {
            path: display_path,
            declarations,
        });
    }
    Ok(outlines)
}

fn extract_file(path: &Path, scope: OutlineScope) -> Result<Vec<String>> {
    let Some(extension) = path.extension().and_then(|ext| ext.to_str()) else {
        return Ok(Vec::new());
    };
    match extension {
        "rs" => {
            let source = fs::read_to_string(path)?;
            Ok(rust::extract(&source, scope))
        }
        "ts" | "mts" | "cts" => {
            let source = fs::read_to_string(path)?;
            Ok(typescript::extract(
                &source,
                scope,
                TypeScriptDialect::TypeScript,
            ))
        }
        "tsx" => {
            let source = fs::read_to_string(path)?;
            Ok(typescript::extract(&source, scope, TypeScriptDialect::Tsx))
        }
        _ => Ok(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_outlines_from_directory_skipping_target() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src");
        let target = dir.path().join("target");
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(&target).unwrap();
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
        fs::write(target.join("gen.rs"), "pub fn ignored() {}\n").unwrap();

        let outlines = collect(
            dir.path(),
            &[dir.path().to_path_buf()],
            OutlineScope::Public,
        )
        .unwrap();

        assert_eq!(outlines.len(), 2);
        assert_eq!(outlines[0].path, PathBuf::from("src/app.ts"));
        assert_eq!(
            outlines[0].declarations,
            vec!["export function greet(name: string): string"]
        );
        assert_eq!(outlines[1].path, PathBuf::from("src/lib.rs"));
        assert_eq!(
            outlines[1].declarations,
            vec!["pub fn greet(name: &str) -> String"]
        );
    }
}
