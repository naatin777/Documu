use serde_json::Value;
use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

pub const GLOSSARY_FILE_NAME: &str = "glossary.yml";
pub const PURPOSE_FILE_NAME: &str = "purpose.yml";
pub const ADR_DIR_NAME: &str = "adr";
pub const GOALS_DIR_NAME: &str = "goals";
pub const REQUIREMENTS_DIR_NAME: &str = "requirements";
pub const GLOSSARY_SCHEMA_YAML: &str = include_str!("../schemas/glossary.schema.yaml");
pub const PURPOSE_SCHEMA_YAML: &str = include_str!("../schemas/purpose.schema.yaml");
pub const ADR_SCHEMA_YAML: &str = include_str!("../schemas/adr.schema.yaml");
pub const GOALS_SCHEMA_YAML: &str = include_str!("../schemas/goals.schema.yaml");
pub const REQUIREMENTS_SCHEMA_YAML: &str = include_str!("../schemas/requirements.schema.yaml");

pub type SemanticValidate = fn(&Value) -> io::Result<()>;
pub type CollectionValidate = fn(&[(PathBuf, Value)]) -> io::Result<()>;

#[derive(Clone, Copy)]
pub enum DocumentLocation {
    File(&'static str),
    Dir(&'static str),
}

pub struct DocumentType {
    pub location: DocumentLocation,
    pub schema_yaml: &'static str,
    pub semantic_validate: Option<SemanticValidate>,
    pub collection_validate: Option<CollectionValidate>,
}

pub const DOCUMENT_TYPES: [DocumentType; 5] = [
    DocumentType {
        location: DocumentLocation::File(GLOSSARY_FILE_NAME),
        schema_yaml: GLOSSARY_SCHEMA_YAML,
        semantic_validate: Some(crate::check::validate_glossary_uniqueness),
        collection_validate: None,
    },
    DocumentType {
        location: DocumentLocation::File(PURPOSE_FILE_NAME),
        schema_yaml: PURPOSE_SCHEMA_YAML,
        semantic_validate: None,
        collection_validate: None,
    },
    DocumentType {
        location: DocumentLocation::Dir(ADR_DIR_NAME),
        schema_yaml: ADR_SCHEMA_YAML,
        semantic_validate: None,
        collection_validate: None,
    },
    DocumentType {
        location: DocumentLocation::Dir(GOALS_DIR_NAME),
        schema_yaml: GOALS_SCHEMA_YAML,
        semantic_validate: None,
        collection_validate: Some(crate::check::validate_goals_graph),
    },
    DocumentType {
        location: DocumentLocation::Dir(REQUIREMENTS_DIR_NAME),
        schema_yaml: REQUIREMENTS_SCHEMA_YAML,
        semantic_validate: None,
        collection_validate: Some(crate::check::validate_requirement_files),
    },
];

pub fn create_docs_scaffold(project_dir: &Path, docs_dir: &Path) -> io::Result<()> {
    let dir = project_dir.join(docs_dir);
    fs::create_dir_all(&dir)?;
    for document in DOCUMENT_TYPES {
        match document.location {
            DocumentLocation::File(file_name) => {
                create_empty_file(&dir.join(file_name))?;
            }
            DocumentLocation::Dir(dir_name) => {
                fs::create_dir_all(dir.join(dir_name))?;
            }
        }
    }
    Ok(())
}

fn create_empty_file(path: &Path) -> io::Result<()> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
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

    #[test]
    fn creates_docs_dir_with_empty_files() {
        let dir = tempfile::tempdir().unwrap();

        create_docs_scaffold(dir.path(), Path::new("docs")).unwrap();

        let docs = dir.path().join("docs");
        for document in DOCUMENT_TYPES {
            match document.location {
                DocumentLocation::File(file_name) => {
                    let content = fs::read_to_string(docs.join(file_name)).unwrap();
                    assert!(content.is_empty());
                }
                DocumentLocation::Dir(dir_name) => {
                    assert!(docs.join(dir_name).is_dir());
                }
            }
        }
    }

    #[test]
    fn creates_nested_docs_dir() {
        let dir = tempfile::tempdir().unwrap();

        create_docs_scaffold(dir.path(), Path::new("docs/guides")).unwrap();

        assert!(
            dir.path()
                .join("docs/guides")
                .join(GLOSSARY_FILE_NAME)
                .exists()
        );
    }

    #[test]
    fn does_not_overwrite_existing_doc_file() {
        let dir = tempfile::tempdir().unwrap();
        let docs = dir.path().join("docs");
        fs::create_dir(&docs).unwrap();
        let path = docs.join(GLOSSARY_FILE_NAME);
        fs::write(&path, "existing").unwrap();

        let error = create_docs_scaffold(dir.path(), Path::new("docs")).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&path).unwrap(), "existing");
    }
}
