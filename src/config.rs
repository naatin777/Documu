use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const CONFIG_FILE_NAME: &str = "documu.yml";

#[derive(Debug, Serialize, Deserialize)]
pub struct Config {
    pub version: u32,
    pub docs_dir: String,
}

impl Config {
    pub fn new(docs_dir: impl Into<String>) -> Self {
        Self {
            version: 1,
            docs_dir: docs_dir.into(),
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
    serde_saphyr::from_str(&content)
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
    fn serializes_default_config() {
        let yaml = serialize_config(&Config::new("docs")).unwrap();

        assert!(yaml.contains("version: 1"));
        assert!(yaml.contains("docs_dir: docs"));
    }

    #[test]
    fn creates_config_file() {
        let dir = test_dir("create");

        let path = create_config_file(&dir, &Config::new("docs")).unwrap();

        assert_eq!(path.file_name().unwrap(), CONFIG_FILE_NAME);
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains("version: 1"));
        assert!(content.contains("docs_dir: docs"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn creates_config_file_with_custom_docs_dir() {
        let dir = test_dir("custom-docs-dir");

        let path = create_config_file(&dir, &Config::new("documentation")).unwrap();

        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains("docs_dir: documentation"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn does_not_overwrite_existing_config() {
        let dir = test_dir("overwrite");
        let path = dir.join(CONFIG_FILE_NAME);
        fs::write(&path, "existing").unwrap();

        let error = create_config_file(&dir, &Config::new("docs")).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&path).unwrap(), "existing");
        fs::remove_dir_all(dir).unwrap();
    }
}
