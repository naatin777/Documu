use super::parse_instance;
use super::requirements::Requirement;
use crate::config::VerifyTarget;
use crate::diagnostic::Diagnostic;
use crate::error::Result;
use crate::id::RequirementId;
use crate::verify_scan;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(crate) fn validate_verification_tests(
    project_dir: &Path,
    requirements: &[(PathBuf, Value)],
    verify_config: &BTreeMap<String, VerifyTarget>,
) -> Result<Vec<Diagnostic>> {
    let mut diagnostics = Vec::new();
    let mut listed: BTreeSet<(PathBuf, String)> = BTreeSet::new();
    for (path, instance) in requirements {
        let Some(id) = RequirementId::parse(&super::file_id(path)) else {
            continue;
        };
        let requirement = match parse_instance::<Requirement>(instance, path) {
            Ok(requirement) => requirement,
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                continue;
            }
        };
        validate_verified_by(
            project_dir,
            &id,
            &requirement,
            &mut listed,
            &mut diagnostics,
        );
    }
    diagnostics.extend(unlisted_test_diagnostics(
        project_dir,
        verify_config,
        &listed,
    )?);
    Ok(diagnostics)
}

fn validate_verified_by(
    project_dir: &Path,
    id: &RequirementId,
    requirement: &Requirement,
    listed: &mut BTreeSet<(PathBuf, String)>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let entries = requirement.verified_by.as_deref().unwrap_or(&[]);
    if entries.is_empty() {
        diagnostics.push(Diagnostic::MissingVerificationTest {
            requirement: id.clone(),
        });
        return;
    }
    let mut seen = BTreeSet::new();
    for entry in entries {
        let key = (entry.file.clone(), entry.test.clone());
        if !seen.insert(key) {
            diagnostics.push(Diagnostic::DuplicateVerificationTest {
                requirement: id.clone(),
                file: entry.file.clone(),
                test: entry.test.clone(),
            });
        }
        let file_path = project_dir.join(&entry.file);
        if !file_path.is_file() {
            diagnostics.push(Diagnostic::VerificationTestFileNotFound {
                requirement: id.clone(),
                file: entry.file.clone(),
            });
            continue;
        }
        let functions = verify_scan::functions_in_file(&file_path);
        let matches: Vec<_> = functions
            .iter()
            .filter(|function| function.name == entry.test)
            .collect();
        if matches.is_empty() {
            diagnostics.push(Diagnostic::VerificationTestNotFound {
                requirement: id.clone(),
                file: entry.file.clone(),
                test: entry.test.clone(),
            });
        } else if !matches.iter().any(|function| function.is_test) {
            diagnostics.push(Diagnostic::VerificationTestNotATest {
                requirement: id.clone(),
                file: entry.file.clone(),
                test: entry.test.clone(),
            });
        } else {
            listed.insert((
                crate::verify_scan::normalize_path(&file_path),
                entry.test.clone(),
            ));
        }
    }
}

fn unlisted_test_diagnostics(
    project_dir: &Path,
    verify_config: &BTreeMap<String, VerifyTarget>,
    listed: &BTreeSet<(PathBuf, String)>,
) -> Result<Vec<Diagnostic>> {
    if !verify_scan::has_scan_targets(verify_config) {
        return Ok(Vec::new());
    }
    let mut diagnostics = Vec::new();
    for test in verify_scan::scan_project_tests(project_dir, verify_config)? {
        if !listed.contains(&(test.path.clone(), test.name.clone())) {
            diagnostics.push(Diagnostic::UnlistedTest {
                path: test.path,
                line: test.line,
                test: test.name,
            });
        }
    }
    Ok(diagnostics)
}
