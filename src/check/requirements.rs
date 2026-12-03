use super::goals::GoalGraph;
use super::parse_instance;
use crate::diagnostic::Diagnostic;
use crate::id::{GoalId, RequirementId};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(Deserialize)]
pub(crate) struct VerifiedBy {
    pub file: String,
    pub test: String,
}

#[derive(Deserialize)]
pub(crate) struct Requirement {
    realizes: Vec<String>,
    pub verified_by: Option<Vec<VerifiedBy>>,
}

pub(crate) fn validate_files(instances: &[(PathBuf, Value)]) -> Vec<Diagnostic> {
    instances
        .iter()
        .filter_map(|(path, _)| {
            if RequirementId::parse(&super::file_id(path)).is_some() {
                None
            } else {
                Some(Diagnostic::InvalidRequirementFilename { path: path.clone() })
            }
        })
        .collect()
}

pub(crate) fn validate_links(
    requirements: &[(PathBuf, Value)],
    graph: &GoalGraph,
) -> Vec<Diagnostic> {
    let mut errors = Vec::new();
    for (path, instance) in requirements {
        let Some(id) = RequirementId::parse(&super::file_id(path)) else {
            continue;
        };
        let requirement = match parse_instance::<Requirement>(instance, path) {
            Ok(requirement) => requirement,
            Err(diagnostic) => {
                errors.push(diagnostic);
                continue;
            }
        };
        let mut seen = BTreeSet::new();
        for target in &requirement.realizes {
            if !seen.insert(target.clone()) {
                errors.push(Diagnostic::DuplicateRealizesTarget {
                    requirement: id.clone(),
                    target: target.clone(),
                });
            }
            let Some(target_id) =
                GoalId::parse(target).filter(|target| graph.goals.contains_key(target))
            else {
                errors.push(Diagnostic::RealizesUnknownGoal {
                    requirement: id.clone(),
                    target: target.clone(),
                });
                continue;
            };
            let goal = &graph.goals[&target_id];
            if !graph.is_terminal(&target_id) {
                errors.push(Diagnostic::RealizesIntermediateGoal {
                    requirement: id.clone(),
                    target: target.clone(),
                });
                continue;
            }
            match goal.responsibility.as_deref() {
                Some("software") | None => {}
                Some(actor) => errors.push(Diagnostic::RealizesNonSoftwareGoal {
                    requirement: id.clone(),
                    target: target.clone(),
                    responsibility: actor.to_string(),
                }),
            }
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::test_helpers::{
        VALID_REQUIREMENT, goal_graph, requirement_files, software_leaf_goals,
    };

    #[test]
    fn requirement_links_to_software_leaf_pass() {
        let goals = software_leaf_goals();
        let requirements = requirement_files(&[("a-requirement", VALID_REQUIREMENT)]);

        assert!(validate_links(&requirements, &goal_graph(&goals)).is_empty());
    }

    #[test]
    fn requirement_realizes_unknown_goal_fails() {
        let goals = software_leaf_goals();
        let requirements = requirement_files(&[(
            "a-requirement",
            &VALID_REQUIREMENT.replace("leaf-goal", "missing-goal"),
        )]);

        let error = validate_links(&requirements, &goal_graph(&goals))
            .iter()
            .map(|diagnostic| diagnostic.to_string())
            .collect::<Vec<_>>()
            .join("\n");

        assert!(
            error
                .to_string()
                .contains("realizes unknown goal: missing-goal")
        );
    }

    #[test]
    fn requirement_realizes_intermediate_goal_fails() {
        let goals = software_leaf_goals();
        let requirements = requirement_files(&[(
            "a-requirement",
            &VALID_REQUIREMENT.replace("leaf-goal", "top-goal"),
        )]);

        let error = validate_links(&requirements, &goal_graph(&goals))
            .iter()
            .map(|diagnostic| diagnostic.to_string())
            .collect::<Vec<_>>()
            .join("\n");

        assert!(
            error
                .to_string()
                .contains("realizes intermediate goal: top-goal")
        );
    }

    #[test]
    fn requirement_realizes_non_software_goal_fails() {
        let goals = software_leaf_goals();
        let requirements = requirement_files(&[(
            "a-requirement",
            &VALID_REQUIREMENT.replace("leaf-goal", "human-goal"),
        )]);

        let error = validate_links(&requirements, &goal_graph(&goals))
            .iter()
            .map(|diagnostic| diagnostic.to_string())
            .collect::<Vec<_>>()
            .join("\n");

        assert!(
            error
                .to_string()
                .contains("realizes goal responsible to human, not software: human-goal")
        );
    }

    #[test]
    fn requirement_duplicate_realizes_fails() {
        let goals = software_leaf_goals();
        let duplicate = VALID_REQUIREMENT.replace(
            "realizes:\n  - leaf-goal\n",
            "realizes:\n  - leaf-goal\n  - leaf-goal\n",
        );
        let requirements = requirement_files(&[("a-requirement", &duplicate)]);

        let error = validate_links(&requirements, &goal_graph(&goals))
            .iter()
            .map(|diagnostic| diagnostic.to_string())
            .collect::<Vec<_>>()
            .join("\n");

        assert!(
            error
                .to_string()
                .contains("duplicate realizes target: leaf-goal")
        );
    }

    #[test]
    fn requirement_invalid_filename_fails() {
        let requirements = requirement_files(&[("Invalid_Name", VALID_REQUIREMENT)]);

        let error = validate_files(&requirements)
            .iter()
            .map(|diagnostic| diagnostic.to_string())
            .collect::<Vec<_>>()
            .join("\n");

        assert!(error.to_string().contains("lowercase"));
    }

    #[test]
    fn requirement_valid_filenames_pass() {
        let requirements = requirement_files(&[("a-requirement", VALID_REQUIREMENT)]);

        assert!(validate_files(&requirements).is_empty());
    }
}
