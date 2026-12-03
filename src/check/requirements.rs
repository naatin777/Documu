use crate::error::Result;
use super::goals::GoalGraph;
use super::{file_id, invalid_data_errors, parse_instance};
use crate::id::{GoalId, RequirementId};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(Deserialize)]
struct Requirement {
    realizes: Vec<String>,
}

pub(crate) fn validate_files(instances: &[(PathBuf, Value)]) -> Result<()> {
    let errors = instances
        .iter()
        .filter_map(|(path, _)| {
            if RequirementId::parse(&file_id(path)).is_some() {
                None
            } else {
                Some(format!(
                    "{}: requirement filename must be lowercase letters, digits, and hyphens, such as unknown-goal-reference-is-error.yml",
                    path.display()
                ))
            }
        })
        .collect::<Vec<_>>();
    invalid_data_errors("requirements are invalid", errors)
}

pub(crate) fn validate_links(
    requirements: &[(PathBuf, Value)],
    graph: &GoalGraph,
) -> Result<()> {
    let mut errors = Vec::new();
    for (path, instance) in requirements {
        let id = file_id(path);
        let requirement = parse_instance::<Requirement>(instance)?;
        let mut seen = BTreeSet::new();
        for target in &requirement.realizes {
            if !seen.insert(target.clone()) {
                errors.push(format!("{id}: duplicate realizes target: {target}"));
            }
            let Some(target_id) =
                GoalId::parse(target).filter(|target| graph.goals.contains_key(target))
            else {
                errors.push(format!("{id}: realizes unknown goal: {target}"));
                continue;
            };
            let goal = &graph.goals[&target_id];
            if !graph.is_terminal(&target_id) {
                errors.push(format!(
                    "{id}: realizes intermediate goal: {target} because it is already realized through its subgoals"
                ));
                continue;
            }
            match goal.responsibility.as_deref() {
                Some("software") | None => {}
                Some(actor) => errors.push(format!(
                    "{id}: realizes goal responsible to {actor}, not software: {target}"
                )),
            }
        }
    }
    invalid_data_errors("requirements are invalid", errors)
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

        validate_links(&requirements, &goal_graph(&goals)).unwrap();
    }

    #[test]
    fn requirement_realizes_unknown_goal_fails() {
        let goals = software_leaf_goals();
        let requirements = requirement_files(&[(
            "a-requirement",
            &VALID_REQUIREMENT.replace("leaf-goal", "missing-goal"),
        )]);

        let error = validate_links(&requirements, &goal_graph(&goals)).unwrap_err();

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

        let error = validate_links(&requirements, &goal_graph(&goals)).unwrap_err();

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

        let error = validate_links(&requirements, &goal_graph(&goals)).unwrap_err();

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

        let error = validate_links(&requirements, &goal_graph(&goals)).unwrap_err();

        assert!(
            error
                .to_string()
                .contains("duplicate realizes target: leaf-goal")
        );
    }

    #[test]
    fn requirement_invalid_filename_fails() {
        let requirements = requirement_files(&[("Invalid_Name", VALID_REQUIREMENT)]);

        let error = validate_files(&requirements).unwrap_err();

        assert!(error.to_string().contains("lowercase"));
    }

    #[test]
    fn requirement_valid_filenames_pass() {
        let requirements = requirement_files(&[("a-requirement", VALID_REQUIREMENT)]);

        validate_files(&requirements).unwrap();
    }
}
