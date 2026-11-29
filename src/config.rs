use serde::Serialize;
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const CONFIG_FILE_NAME: &str = "documu.yml";

#[derive(Debug, Serialize)]
pub struct Config {
    pub version: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self { version: 1 }
    }
}

pub fn create_config_file(dir: &Path) -> io::Result<PathBuf> {
    let path = dir.join(CONFIG_FILE_NAME);
    let yaml = serialize_config(&Config::default())?;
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
        let yaml = serialize_config(&Config::default()).unwrap();

        assert!(yaml.contains("version: 1"));
    }

    #[test]
    fn creates_config_file() {
        let dir = test_dir("create");

        let path = create_config_file(&dir).unwrap();

        assert_eq!(path.file_name().unwrap(), CONFIG_FILE_NAME);
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains("version: 1"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn does_not_overwrite_existing_config() {
        let dir = test_dir("overwrite");
        let path = dir.join(CONFIG_FILE_NAME);
        fs::write(&path, "existing").unwrap();

        let error = create_config_file(&dir).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&path).unwrap(), "existing");
        fs::remove_dir_all(dir).unwrap();
    }
}
