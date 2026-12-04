mod rust;

use crate::error::Result;
use crate::outline::{OutlineScope, SourceFile, SourceLanguage, collect_source_files, parse};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub fn run(paths: &[PathBuf], scope: OutlineScope) -> Result<()> {
    let project_dir = std::env::current_dir()?;
    let targets = if paths.is_empty() {
        vec![project_dir.clone()]
    } else {
        paths.to_vec()
    };
    let source_files = collect_source_files(&project_dir, &targets)?;
    let mut names = Vec::new();
    for file in rust_source_files(&source_files, &project_dir) {
        let source = fs::read_to_string(&file.path)?;
        let items = parse(&source, scope);
        names.extend(rust::qualified_names(
            &rust::module_path(&file.path),
            &items,
        ));
    }
    names.sort();
    names.dedup();
    let mut output = String::new();
    for name in names {
        output.push_str(&name);
        output.push('\n');
    }
    io::stdout().lock().write_all(output.as_bytes())?;
    Ok(())
}

fn rust_source_files<'a>(
    files: &'a [SourceFile],
    project_dir: &Path,
) -> impl Iterator<Item = &'a SourceFile> {
    files.iter().filter(move |file| {
        file.language == SourceLanguage::Rust && !is_in_tests_directory(&file.path, project_dir)
    })
}

fn is_in_tests_directory(path: &Path, project_dir: &Path) -> bool {
    let relative = path.strip_prefix(project_dir).unwrap_or(path);
    relative.components().any(|c| c.as_os_str() == "tests")
}
