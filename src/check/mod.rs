pub(crate) mod glossary;
pub(crate) mod schema;

use crate::config::load_config;
use crate::diagnostic::Diagnostic;
use crate::docs::{DOCUMENT_TYPES, DocumentLocation};
use crate::error::Result;
use std::path::Path;

pub fn run() -> Result<bool> {
    let project_dir = std::env::current_dir()?;
    let config = load_config(&project_dir)?;
    let docs_dir = project_dir.join(&config.docs_dir);
    let mut diagnostics = Vec::new();
    validate_documents(&docs_dir, &mut diagnostics)?;
    let clean = diagnostics.is_empty();
    if !clean {
        let message = diagnostics
            .iter()
            .map(|diagnostic| diagnostic.to_string())
            .collect::<Vec<_>>()
            .join("\n\n");
        eprintln!("{message}");
    }
    Ok(clean)
}

fn validate_documents(docs_dir: &Path, diagnostics: &mut Vec<Diagnostic>) -> Result<()> {
    for document in DOCUMENT_TYPES {
        match document.location {
            DocumentLocation::File(file_name) => {
                let path = docs_dir.join(file_name);
                match schema::validate_file(&path, &document) {
                    Ok(_) => println!("{}: valid", path.display()),
                    Err(file_diagnostics) => diagnostics.extend(file_diagnostics),
                }
            }
            DocumentLocation::Dir(dir_name) => {
                let dir = docs_dir.join(dir_name);
                if dir.is_dir() {
                    for path in schema::yaml_files(&dir)? {
                        match schema::validate_file(&path, &document) {
                            Ok(_) => println!("{}: valid", path.display()),
                            Err(file_diagnostics) => diagnostics.extend(file_diagnostics),
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
