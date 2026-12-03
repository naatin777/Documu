mod rust;

use crate::error::Result;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const IGNORED_DIR_NAMES: [&str; 6] = ["target", "node_modules", "dist", "build", ".git", ".venv"];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutlineScope {
    PublicAndTests,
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
    write(&outlines, &mut io::stdout().lock())
}

pub fn collect(
    project_dir: &Path,
    paths: &[PathBuf],
    scope: OutlineScope,
) -> Result<Vec<FileOutline>> {
    let files = collect_source_files(project_dir, paths)?;
    let mut outlines = Vec::new();
    for file in files {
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

pub fn write(outlines: &[FileOutline], writer: &mut impl Write) -> Result<()> {
    for (index, outline) in outlines.iter().enumerate() {
        if index > 0 {
            writeln!(writer)?;
        }
        writeln!(writer, "// {}", outline.path.display())?;
        for declaration in &outline.declarations {
            writeln!(writer, "{declaration}")?;
        }
    }
    Ok(())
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
        _ => Ok(Vec::new()),
    }
}

fn collect_source_files(project_dir: &Path, paths: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for path in paths {
        let target = if path.is_absolute() {
            path.clone()
        } else {
            project_dir.join(path)
        };
        if target.is_dir() {
            walk_dir(&target, &mut files)?;
        } else {
            fs::metadata(&target)?;
            files.push(target);
        }
    }
    files.sort();
    files.dedup();
    Ok(files)
}

fn walk_dir(dir: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            if should_skip_dir(&path) {
                continue;
            }
            walk_dir(&path, files)?;
        } else if is_supported_file(&path) {
            files.push(path);
        }
    }
    Ok(())
}

fn should_skip_dir(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with('.') || IGNORED_DIR_NAMES.contains(&name))
}

fn is_supported_file(path: &Path) -> bool {
    matches!(path.extension().and_then(|ext| ext.to_str()), Some("rs"))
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
        fs::write(target.join("gen.rs"), "pub fn ignored() {}\n").unwrap();

        let outlines = collect(
            dir.path(),
            &[dir.path().to_path_buf()],
            OutlineScope::PublicAndTests,
        )
        .unwrap();

        assert_eq!(outlines.len(), 1);
        assert_eq!(outlines[0].path, PathBuf::from("src/lib.rs"));
        assert_eq!(
            outlines[0].declarations,
            vec!["pub fn greet(name: &str) -> String"]
        );
    }

    #[test]
    fn writes_formatted_outlines() {
        let outlines = vec![
            FileOutline {
                path: PathBuf::from("src/a.rs"),
                declarations: vec!["pub fn a()".to_string()],
            },
            FileOutline {
                path: PathBuf::from("src/b.rs"),
                declarations: vec!["pub fn b()".to_string()],
            },
        ];
        let mut output = Vec::new();

        write(&outlines, &mut output).unwrap();

        assert_eq!(
            String::from_utf8(output).unwrap(),
            "// src/a.rs\npub fn a()\n\n// src/b.rs\npub fn b()\n"
        );
    }
}
