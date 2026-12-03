use crate::config::VerifyTarget;
use crate::diagnostic::Diagnostic;
use std::collections::BTreeMap;
use std::path::Path;

pub enum Language {
    Rust,
    Kotlin,
}

impl Language {
    fn from_key(key: &str) -> Option<Self> {
        match key {
            "rust" => Some(Self::Rust),
            "kotlin" => Some(Self::Kotlin),
            _ => None,
        }
    }
}

pub fn scan_target_diagnostics(
    project_dir: &Path,
    verify: &BTreeMap<String, VerifyTarget>,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for (key, target) in verify {
        if Language::from_key(key).is_none() {
            diagnostics.push(Diagnostic::UnsupportedVerifyLanguage {
                language: key.clone(),
            });
        }
        for dir in &target.dirs {
            if !project_dir.join(dir).is_dir() {
                diagnostics.push(Diagnostic::VerifyDirNotFound {
                    language: key.clone(),
                    dir: dir.clone(),
                });
            }
        }
    }
    diagnostics
}
