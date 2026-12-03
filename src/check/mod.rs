pub(crate) mod glossary;
pub(crate) mod goals;
pub(crate) mod requirements;
pub(crate) mod schema;
pub(crate) mod verify;

use crate::config::load_config;
use crate::diagnostic::Diagnostic;
use crate::docs::{DOCUMENT_TYPES, DocumentLocation};
use crate::error::Result;
use crate::id::RequirementId;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub fn run() -> Result<bool> {
    let project_dir = std::env::current_dir()?;
    let config = load_config(&project_dir)?;
    let docs_dir = project_dir.join(&config.docs_dir);
    let mut diagnostics = Vec::new();
    let clean_dirs = validate_documents(&docs_dir, &mut diagnostics)?;
    validate_requirement_goal_links(&clean_dirs, &mut diagnostics);
    validate_verify_scan(&project_dir, &config.verify, &clean_dirs, &mut diagnostics)?;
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

type CleanDocuments = BTreeMap<&'static str, Vec<(PathBuf, Value)>>;

fn validate_documents(
    docs_dir: &Path,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<CleanDocuments> {
    let mut clean_dirs: CleanDocuments = BTreeMap::new();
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
                    let mut instances = Vec::new();
                    let diagnostic_count_before = diagnostics.len();
                    for path in schema::yaml_files(&dir)? {
                        match schema::validate_file(&path, &document) {
                            Ok(instance) => {
                                println!("{}: valid", path.display());
                                instances.push((path, instance));
                            }
                            Err(file_diagnostics) => diagnostics.extend(file_diagnostics),
                        }
                    }
                    if diagnostics.len() == diagnostic_count_before {
                        let collection_diagnostics = document
                            .collection_validate
                            .map(|validate| validate(&instances))
                            .unwrap_or_default();
                        if collection_diagnostics.is_empty() {
                            clean_dirs.insert(dir_name, instances);
                        } else {
                            diagnostics.extend(collection_diagnostics);
                        }
                    }
                }
            }
        }
    }
    Ok(clean_dirs)
}

fn validate_requirement_goal_links(clean_dirs: &CleanDocuments, diagnostics: &mut Vec<Diagnostic>) {
    if let (Some(requirements), Some(goals)) = (
        clean_dirs.get(crate::docs::REQUIREMENTS_DIR_NAME),
        clean_dirs.get(crate::docs::GOALS_DIR_NAME),
    ) {
        match goals::GoalGraph::build(goals) {
            Ok(graph) => diagnostics.extend(requirements::validate_links(requirements, &graph)),
            Err(diagnostic) => diagnostics.push(diagnostic),
        }
    }
}

fn validate_verify_scan(
    project_dir: &Path,
    verify_config: &BTreeMap<String, crate::config::VerifyTarget>,
    clean_dirs: &CleanDocuments,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<()> {
    diagnostics.extend(crate::verify_scan::scan_target_diagnostics(
        project_dir,
        verify_config,
    ));
    if crate::verify_scan::has_scan_targets(verify_config)
        && let Some(requirements) = clean_dirs.get(crate::docs::REQUIREMENTS_DIR_NAME)
    {
        let ids: BTreeSet<RequirementId> = requirements
            .iter()
            .filter_map(|(path, _)| RequirementId::parse(&file_id(path)))
            .collect();
        let references = crate::verify_scan::scan_project(project_dir, verify_config)?;
        diagnostics.extend(verify::validate_references(&ids, &references));
    }
    Ok(())
}

pub(super) fn file_id(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub(super) fn parse_instance<T: serde::de::DeserializeOwned>(
    instance: &Value,
    path: &Path,
) -> std::result::Result<T, Diagnostic> {
    serde_json::from_value(instance.clone()).map_err(|error| Diagnostic::InvalidStructure {
        path: path.to_path_buf(),
        message: error.to_string(),
    })
}

#[cfg(test)]
pub(crate) mod test_helpers {
    use super::goals::GoalGraph;
    use super::schema::validate_document;
    use crate::docs::{GOALS_SCHEMA_YAML, REQUIREMENTS_SCHEMA_YAML};
    use serde_json::Value;
    use std::path::PathBuf;

    pub(crate) const VALID_REQUIREMENT: &str = "version: 1\nstatement: Unknown references are reported as errors\nrealizes:\n  - leaf-goal\nfit_criterion:\n  - given: a goal file references missing-goal\n    when: running documu check\n    then: the error output names missing-goal\n";

    pub(crate) fn goal_files(entries: &[(&str, &str)]) -> Vec<(PathBuf, Value)> {
        entries
            .iter()
            .map(|(name, content)| {
                let path = PathBuf::from(format!("{name}.yml"));
                let instance = validate_document(content, GOALS_SCHEMA_YAML, &path).unwrap();
                (path, instance)
            })
            .collect()
    }

    pub(crate) fn goal_graph(instances: &[(PathBuf, Value)]) -> GoalGraph {
        GoalGraph::build(instances).unwrap()
    }

    pub(crate) fn requirement_files(entries: &[(&str, &str)]) -> Vec<(PathBuf, Value)> {
        entries
            .iter()
            .map(|(name, content)| {
                let path = PathBuf::from(format!("{name}.yml"));
                let instance = validate_document(content, REQUIREMENTS_SCHEMA_YAML, &path).unwrap();
                (path, instance)
            })
            .collect()
    }

    pub(crate) fn software_leaf_goals() -> Vec<(PathBuf, Value)> {
        goal_files(&[
            (
                "top-goal",
                "version: 1\nstatement: top\nrefines:\n  - purpose\n",
            ),
            (
                "leaf-goal",
                "version: 1\nstatement: leaf\nrefines:\n  - top-goal\nresponsibility: software\n",
            ),
            (
                "human-goal",
                "version: 1\nstatement: human leaf\nrefines:\n  - top-goal\nresponsibility: human\n",
            ),
        ])
    }
}
