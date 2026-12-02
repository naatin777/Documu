use crate::config::{CONFIG_FILE_NAME, Config, create_file};
use crate::docs::{DOCUMENT_TYPES, DocumentLocation, create_docs_scaffold};
use std::io;
use std::path::{Path, PathBuf};

pub fn run(docs_dir: &Path) -> io::Result<()> {
    let project_dir = std::env::current_dir()?;
    let existing = existing_files_written_by_init(&project_dir, docs_dir);
    if !existing.is_empty() {
        let file_list = existing
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("files already exist: {file_list}"),
        ));
    }
    create_file(
        &project_dir,
        &Config::new(docs_dir.to_string_lossy().into_owned()),
    )?;
    create_docs_scaffold(&project_dir, docs_dir)?;
    println!("Created {CONFIG_FILE_NAME}");
    Ok(())
}

fn existing_files_written_by_init(project_dir: &Path, docs_dir: &Path) -> Vec<PathBuf> {
    let mut paths = vec![PathBuf::from(CONFIG_FILE_NAME)];
    paths.extend(
        DOCUMENT_TYPES
            .iter()
            .filter_map(|document| match document.location {
                DocumentLocation::File(file_name) => Some(Path::new(docs_dir).join(file_name)),
                DocumentLocation::Dir(_) => None,
            }),
    );
    paths
        .into_iter()
        .filter(|path| project_dir.join(path).exists())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn no_existing_files_in_empty_dir() {
        let dir = tempfile::tempdir().unwrap();

        assert!(existing_files_written_by_init(dir.path(), Path::new("docs")).is_empty());
    }

    #[test]
    fn detects_existing_config_file() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(CONFIG_FILE_NAME), "version: 1").unwrap();

        let existing = existing_files_written_by_init(dir.path(), Path::new("docs"));

        assert_eq!(existing, vec![PathBuf::from(CONFIG_FILE_NAME)]);
    }

    #[test]
    fn detects_existing_doc_files() {
        let dir = tempfile::tempdir().unwrap();
        let docs = dir.path().join("docs");
        fs::create_dir(&docs).unwrap();
        fs::write(docs.join("glossary.yml"), "").unwrap();
        fs::write(docs.join("purpose.yml"), "").unwrap();

        let existing = existing_files_written_by_init(dir.path(), Path::new("docs"));

        assert_eq!(
            existing,
            vec![
                Path::new("docs").join("glossary.yml"),
                Path::new("docs").join("purpose.yml"),
            ]
        );
    }

    #[test]
    fn detects_files_in_custom_docs_dir() {
        let dir = tempfile::tempdir().unwrap();
        let docs = dir.path().join("documentation");
        fs::create_dir(&docs).unwrap();
        fs::write(docs.join("glossary.yml"), "").unwrap();

        let existing = existing_files_written_by_init(dir.path(), Path::new("documentation"));

        assert_eq!(
            existing,
            vec![Path::new("documentation").join("glossary.yml")]
        );
    }
}
