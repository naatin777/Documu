use crate::config::{CONFIG_FILE_NAME, Config, create_config_file};
use crate::docs::{DOCUMENT_TYPES, create_docs_scaffold};
use std::io;
use std::path::{Path, PathBuf};

pub fn run(docs_dir: &str) -> io::Result<()> {
    let project_dir = std::env::current_dir()?;
    let existing = existing_init_files(&project_dir, docs_dir);
    if !existing.is_empty() {
        let names = existing
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("files already exist: {names}"),
        ));
    }
    create_config_file(&project_dir, &Config::new(docs_dir))?;
    create_docs_scaffold(&project_dir, docs_dir).map(|_| ())
}

fn existing_init_files(project_dir: &Path, docs_dir: &str) -> Vec<PathBuf> {
    let mut paths = vec![PathBuf::from(CONFIG_FILE_NAME)];
    paths.extend(
        DOCUMENT_TYPES
            .iter()
            .map(|document| Path::new(docs_dir).join(document.file_name)),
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
    use std::time::{SystemTime, UNIX_EPOCH};

    fn test_dir(name: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("documu-{name}-{}-{unique}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        dir
    }

    #[test]
    fn no_existing_files_in_empty_dir() {
        let dir = test_dir("no-existing");

        assert!(existing_init_files(&dir, "docs").is_empty());

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn detects_existing_config_file() {
        let dir = test_dir("existing-config");
        fs::write(dir.join(CONFIG_FILE_NAME), "version: 1").unwrap();

        let existing = existing_init_files(&dir, "docs");

        assert_eq!(existing, vec![PathBuf::from(CONFIG_FILE_NAME)]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn detects_existing_doc_files() {
        let dir = test_dir("existing-docs");
        let docs = dir.join("docs");
        fs::create_dir(&docs).unwrap();
        fs::write(docs.join("glossary.yml"), "").unwrap();
        fs::write(docs.join("purpose.yml"), "").unwrap();

        let existing = existing_init_files(&dir, "docs");

        assert_eq!(
            existing,
            vec![
                Path::new("docs").join("glossary.yml"),
                Path::new("docs").join("purpose.yml"),
            ]
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn detects_files_in_custom_docs_dir() {
        let dir = test_dir("existing-custom");
        let docs = dir.join("documentation");
        fs::create_dir(&docs).unwrap();
        fs::write(docs.join("glossary.yml"), "").unwrap();

        let existing = existing_init_files(&dir, "documentation");

        assert_eq!(
            existing,
            vec![Path::new("documentation").join("glossary.yml")]
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
