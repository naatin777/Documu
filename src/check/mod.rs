pub(crate) mod glossary;
pub(crate) mod goals;
pub(crate) mod requirements;
pub(crate) mod schema;
pub(crate) mod verify;

use crate::config::load_config;
use crate::docs::{DOCUMENT_TYPES, DocumentLocation};
use crate::id::RequirementId;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

pub fn run() -> io::Result<()> {
    let project_dir = std::env::current_dir()?;
    let config = load_config(&project_dir)?;
    let docs_dir = project_dir.join(&config.docs_dir);
    let mut errors = Vec::new();
    let clean_dirs = validate_documents(&docs_dir, &mut errors)?;
    validate_requirement_goal_links(&clean_dirs, &mut errors);
    validate_verify_scan(&project_dir, &config.verify, &clean_dirs, &mut errors);
    combine_errors(errors)
}

type CleanDocuments = BTreeMap<&'static str, Vec<(PathBuf, Value)>>;

fn validate_documents(docs_dir: &Path, errors: &mut Vec<io::Error>) -> io::Result<CleanDocuments> {
    let mut clean_dirs: CleanDocuments = BTreeMap::new();
    for document in DOCUMENT_TYPES {
        match document.location {
            DocumentLocation::File(file_name) => {
                let path = docs_dir.join(file_name);
                match schema::validate_file(&path, &document) {
                    Ok(_) => println!("{}: valid", path.display()),
                    Err(error) => errors.push(error),
                }
            }
            DocumentLocation::Dir(dir_name) => {
                let dir = docs_dir.join(dir_name);
                if dir.is_dir() {
                    let mut instances = Vec::new();
                    let error_count_before = errors.len();
                    for path in schema::yaml_files(&dir)? {
                        match schema::validate_file(&path, &document) {
                            Ok(instance) => {
                                println!("{}: valid", path.display());
                                instances.push((path, instance));
                            }
                            Err(error) => errors.push(error),
                        }
                    }
                    if errors.len() == error_count_before {
                        let collection_error = document
                            .collection_validate
                            .and_then(|validate| validate(&instances).err());
                        match collection_error {
                            Some(error) => errors.push(error),
                            None => {
                                clean_dirs.insert(dir_name, instances);
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(clean_dirs)
}

fn validate_requirement_goal_links(clean_dirs: &CleanDocuments, errors: &mut Vec<io::Error>) {
    if let (Some(requirements), Some(goals)) = (
        clean_dirs.get(crate::docs::REQUIREMENTS_DIR_NAME),
        clean_dirs.get(crate::docs::GOALS_DIR_NAME),
    ) {
        match goals::GoalGraph::build(goals) {
            Ok(graph) => {
                if let Err(error) = requirements::validate_links(requirements, &graph) {
                    errors.push(error);
                }
            }
            Err(error) => errors.push(error),
        }
    }
}

fn validate_verify_scan(
    project_dir: &Path,
    verify_config: &BTreeMap<String, crate::config::VerifyTarget>,
    clean_dirs: &CleanDocuments,
    errors: &mut Vec<io::Error>,
) {
    for message in crate::verify_scan::scan_target_errors(project_dir, verify_config) {
        errors.push(io::Error::new(io::ErrorKind::InvalidData, message));
    }
    if crate::verify_scan::has_scan_targets(verify_config)
        && let Some(requirements) = clean_dirs.get(crate::docs::REQUIREMENTS_DIR_NAME)
    {
        let ids: BTreeSet<RequirementId> = requirements
            .iter()
            .filter_map(|(path, _)| RequirementId::parse(&file_id(path)))
            .collect();
        match crate::verify_scan::scan_project(project_dir, verify_config) {
            Ok(references) => {
                if let Err(error) = verify::validate_references(&ids, &references) {
                    errors.push(error);
                }
            }
            Err(error) => errors.push(error),
        }
    }
}

fn combine_errors(errors: Vec<io::Error>) -> io::Result<()> {
    if errors.is_empty() {
        Ok(())
    } else {
        let kind = errors[0].kind();
        let message = errors
            .into_iter()
            .map(|error| error.to_string())
            .collect::<Vec<_>>()
            .join("\n\n");
        Err(io::Error::new(kind, message))
    }
}

pub(super) fn file_id(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub(super) fn invalid_data_errors(header: &str, errors: Vec<String>) -> io::Result<()> {
    if errors.is_empty() {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{header}\n{}", errors.join("\n")),
        ))
    }
}

pub(super) fn parse_instance<T: serde::de::DeserializeOwned>(instance: &Value) -> io::Result<T> {
    serde_json::from_value(instance.clone())
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))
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
                let instance = validate_document(content, GOALS_SCHEMA_YAML).unwrap();
                (PathBuf::from(format!("{name}.yml")), instance)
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
                let instance = validate_document(content, REQUIREMENTS_SCHEMA_YAML).unwrap();
                (PathBuf::from(format!("{name}.yml")), instance)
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
