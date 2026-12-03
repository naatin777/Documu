use std::io;
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] io::Error),

    #[error("files already exist: {}", .files.iter().map(|file| file.display().to_string()).collect::<Vec<_>>().join(", "))]
    AlreadyExists { files: Vec<PathBuf> },

    #[error("documu.yml not found. Run `documu init` first")]
    ConfigNotFound,

    #[error("{0}")]
    InvalidConfig(String),
}

pub type Result<T> = std::result::Result<T, Error>;
