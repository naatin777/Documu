use std::path::PathBuf;

#[derive(thiserror::Error, Debug)]
pub enum Diagnostic {
    // document file structure
    #[error("{}: not found", path.display())]
    DocumentNotFound { path: PathBuf },
    #[error("{}: is empty", path.display())]
    DocumentEmpty { path: PathBuf },
    #[error("{}: {message}", path.display())]
    DocumentUnreadable { path: PathBuf, message: String },
    #[error("{}: is invalid\n{message}", path.display())]
    InvalidYaml { path: PathBuf, message: String },
    #[error("{}: is invalid\n{}", path.display(), errors.join("\n"))]
    SchemaMismatch { path: PathBuf, errors: Vec<String> },
}
