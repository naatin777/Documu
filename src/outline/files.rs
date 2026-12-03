use crate::error::Result;
use std::fs;
use std::path::{Path, PathBuf};

const IGNORED_DIR_NAMES: [&str; 6] = ["target", "node_modules", "dist", "build", ".git", ".venv"];

pub(super) fn collect_source_files(project_dir: &Path, paths: &[PathBuf]) -> Result<Vec<PathBuf>> {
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
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("rs" | "ts" | "tsx" | "mts" | "cts")
    )
}
