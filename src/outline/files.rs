use super::SourceLanguage;
use crate::error::Result;
use ignore::WalkBuilder;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(super) struct SourceFile {
    pub path: PathBuf,
    pub language: SourceLanguage,
}

pub(super) fn collect_source_files(
    project_dir: &Path,
    paths: &[PathBuf],
) -> Result<Vec<SourceFile>> {
    let mut files = Vec::new();
    for path in paths {
        let target = if path.is_absolute() {
            path.clone()
        } else {
            project_dir.join(path)
        };
        if target.is_dir() {
            collect_source_files_in_dir(&target, &mut files)?;
        } else {
            fs::metadata(&target)?;
            if let Some(language) = SourceLanguage::from_path(&target) {
                files.push(SourceFile {
                    path: target,
                    language,
                });
            }
        }
    }
    files.sort();
    files.dedup();
    Ok(files)
}

fn collect_source_files_in_dir(dir: &Path, files: &mut Vec<SourceFile>) -> Result<()> {
    let walker = WalkBuilder::new(dir).require_git(false).build();
    for entry in walker {
        let entry = entry.map_err(|error| io::Error::other(error.to_string()))?;
        let path = entry.path();
        if path.is_file()
            && let Some(language) = SourceLanguage::from_path(path)
        {
            files.push(SourceFile {
                path: path.to_path_buf(),
                language,
            });
        }
    }
    Ok(())
}
