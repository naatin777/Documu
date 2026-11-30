use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

pub const GLOSSARY_FILE_NAME: &str = "glossary.yml";
pub const PURPOSE_FILE_NAME: &str = "purpose.yml";
pub const GLOSSARY_SCHEMA_YAML: &str = include_str!("../schemas/glossary.schema.yaml");
pub const PURPOSE_SCHEMA_YAML: &str = include_str!("../schemas/purpose.schema.yaml");

pub struct DocumentType {
    pub file_name: &'static str,
    pub schema_yaml: &'static str,
}

pub const DOCUMENT_TYPES: [DocumentType; 2] = [
    DocumentType {
        file_name: GLOSSARY_FILE_NAME,
        schema_yaml: GLOSSARY_SCHEMA_YAML,
    },
    DocumentType {
        file_name: PURPOSE_FILE_NAME,
        schema_yaml: PURPOSE_SCHEMA_YAML,
    },
];

pub fn create_docs_scaffold(project_dir: &Path, docs_dir: &str) -> io::Result<PathBuf> {
    let dir = project_dir.join(docs_dir);
    fs::create_dir_all(&dir)?;
    for document in DOCUMENT_TYPES {
        create_empty_file(&dir.join(document.file_name), document.file_name)?;
    }
    Ok(dir)
}

fn create_empty_file(path: &Path, name: &str) -> io::Result<()> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map(|_| ())
        .map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!("{name} already exists"),
                )
            } else {
                error
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn creates_docs_dir_with_empty_files() {
        let dir = test_dir("scaffold");

        let docs = create_docs_scaffold(&dir, "docs").unwrap();

        assert_eq!(docs, dir.join("docs"));
        for document in DOCUMENT_TYPES {
            let content = fs::read_to_string(docs.join(document.file_name)).unwrap();
            assert!(content.is_empty());
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn creates_nested_docs_dir() {
        let dir = test_dir("nested");

        let docs = create_docs_scaffold(&dir, "docs/guides").unwrap();

        assert!(docs.join(GLOSSARY_FILE_NAME).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn does_not_overwrite_existing_doc_file() {
        let dir = test_dir("overwrite");
        let docs = dir.join("docs");
        fs::create_dir(&docs).unwrap();
        let path = docs.join(GLOSSARY_FILE_NAME);
        fs::write(&path, "existing").unwrap();

        let error = create_docs_scaffold(&dir, "docs").unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&path).unwrap(), "existing");
        fs::remove_dir_all(dir).unwrap();
    }
}
