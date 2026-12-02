use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const CONFIG_FILE_NAME: &str = "documu.yml";

#[derive(Debug, Serialize, Deserialize)]
pub struct Config {
    pub version: u32,
    pub docs_dir: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub verify: BTreeMap<String, VerifyTarget>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerifyTarget {
    pub dirs: Vec<String>,
}

impl Config {
    pub fn new(docs_dir: impl Into<String>) -> Self {
        Self {
            version: 1,
            docs_dir: docs_dir.into(),
            verify: BTreeMap::new(),
        }
    }
}

pub fn load_config(project_dir: &Path) -> io::Result<Config> {
    let path = project_dir.join(CONFIG_FILE_NAME);
    let content = fs::read_to_string(&path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("{CONFIG_FILE_NAME} not found. Run `documu init` first"),
            )
        } else {
            error
        }
    })?;
    serde_saphyr::from_str_with_options(
        &content,
        serde_saphyr::options! {
            strict_booleans: true,
            underscored_numbers_as_strings: true,
        },
    )
    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

pub fn create_config_file(project_dir: &Path, config: &Config) -> io::Result<PathBuf> {
    let path = project_dir.join(CONFIG_FILE_NAME);
    let yaml = serialize_config(config)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!("{CONFIG_FILE_NAME} already exists"),
                )
            } else {
                error
            }
        })?;
    file.write_all(yaml.as_bytes())?;
    Ok(path)
}

fn serialize_config(config: &Config) -> io::Result<String> {
    serde_saphyr::to_string(config)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn serializes_default_config() {
        let yaml = serialize_config(&Config::new("docs")).unwrap();

        assert!(yaml.contains("version: 1"));
        assert!(yaml.contains("docs_dir: docs"));
        assert!(!yaml.contains("verify"));
    }

    #[test]
    fn creates_config_file() {
        let dir = tempfile::tempdir().unwrap();

        let path = create_config_file(dir.path(), &Config::new("docs")).unwrap();

        assert_eq!(path.file_name().unwrap(), CONFIG_FILE_NAME);
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains("version: 1"));
        assert!(content.contains("docs_dir: docs"));
    }

    #[test]
    fn creates_config_file_with_custom_docs_dir() {
        let dir = tempfile::tempdir().unwrap();

        let path = create_config_file(dir.path(), &Config::new("documentation")).unwrap();

        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains("docs_dir: documentation"));
    }

    #[test]
    fn does_not_overwrite_existing_config() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CONFIG_FILE_NAME);
        fs::write(&path, "existing").unwrap();

        let error = create_config_file(dir.path(), &Config::new("docs")).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&path).unwrap(), "existing");
    }
}
