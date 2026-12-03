use super::{file_id, parse_instance};
use crate::id::GoalId;
use crate::violation::Violation;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Deserialize)]
pub(crate) struct Goal {
    refines: Vec<String>,
    pub(crate) responsibility: Option<String>,
}

enum RefinesTarget {
    Purpose,
    Goal(GoalId),
}

impl RefinesTarget {
    fn parse(target: &str) -> Option<Self> {
        if target == "purpose" {
            Some(Self::Purpose)
        } else {
            GoalId::parse(target).map(Self::Goal)
        }
    }
}

pub(crate) struct GoalGraph {
    pub(crate) goals: BTreeMap<GoalId, Goal>,
    children: BTreeMap<GoalId, Vec<GoalId>>,
}

impl GoalGraph {
    pub(crate) fn build(instances: &[(PathBuf, Value)]) -> Result<Self, Violation> {
        let mut goals = BTreeMap::new();
        for (path, instance) in instances {
            let goal = parse_instance::<Goal>(instance)
                .map_err(|violation| violation.with_path(path.clone()))?;
            if let Some(id) = GoalId::parse(&file_id(path)) {
                goals.insert(id, goal);
            }
        }
        let mut children: BTreeMap<GoalId, Vec<GoalId>> = BTreeMap::new();
        for (id, goal) in &goals {
            for target in &goal.refines {
                if let Some(RefinesTarget::Goal(target)) = RefinesTarget::parse(target) {
                    children.entry(target).or_default().push(id.clone());
                }
            }
        }
        Ok(Self { goals, children })
    }

    pub(crate) fn is_terminal(&self, id: &GoalId) -> bool {
        self.children.get(id).is_none_or(|list| list.is_empty())
    }
}

pub(crate) fn validate(instances: &[(PathBuf, Value)]) -> Vec<Violation> {
    let mut errors = Vec::new();
    for (path, _) in instances {
        if GoalId::parse(&file_id(path)).is_none() {
            errors.push(Violation::new(format!(
                "{}: goal filename must be lowercase letters, digits, and hyphens, such as prevent-scope-creep.yml",
                path.display()
            )));
        }
    }
    let graph = match GoalGraph::build(instances) {
        Ok(graph) => graph,
        Err(violation) => {
            errors.push(violation);
            return errors;
        }
    };
    for (id, goal) in &graph.goals {
        let mut seen = BTreeSet::new();
        for target in &goal.refines {
            if !seen.insert(target.clone()) {
                errors.push(Violation::new(format!(
                    "{id}: duplicate refines target: {target}"
                )));
            }
            let known = match RefinesTarget::parse(target) {
                Some(RefinesTarget::Purpose) => true,
                Some(RefinesTarget::Goal(target_id)) => graph.goals.contains_key(&target_id),
                None => false,
            };
            if !known {
                errors.push(Violation::new(format!(
                    "{id}: refines unknown goal: {target}"
                )));
            }
        }
    }
    errors.extend(cycle_errors(&graph));
    for (id, goal) in &graph.goals {
        match (graph.is_terminal(id), &goal.responsibility) {
            (false, Some(_)) => errors.push(Violation::new(format!(
                "{id}: intermediate goal must not have responsibility because it is refined by other goals"
            ))),
            (true, None) => errors.push(Violation::new(format!(
                "{id}: terminal goal must have responsibility because no other goal refines it"
            ))),
            _ => {}
        }
    }
    errors
}

fn cycle_errors(graph: &GoalGraph) -> Vec<Violation> {
    let mut errors = BTreeSet::new();
    // 0: unvisited, 1: on the current path, 2: finished
    let mut state: BTreeMap<GoalId, u8> = BTreeMap::new();
    for start in graph.goals.keys() {
        if state.get(start).copied().unwrap_or(0) != 0 {
            continue;
        }
        let mut stack: Vec<(GoalId, usize)> = vec![(start.clone(), 0)];
        let mut on_path = BTreeSet::from([start.clone()]);
        state.insert(start.clone(), 1);
        while let Some((node, index)) = stack.last().cloned() {
            let parents = graph
                .goals
                .get(&node)
                .map(|goal| {
                    goal.refines
                        .iter()
                        .filter_map(|target| match RefinesTarget::parse(target) {
                            Some(RefinesTarget::Goal(id)) if graph.goals.contains_key(&id) => {
                                Some(id)
                            }
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if index < parents.len() {
                stack.last_mut().unwrap().1 += 1;
                let next = &parents[index];
                if on_path.contains(next) {
                    errors.insert(format!("{node}: refinement cycle detected through {next}"));
                } else if state.get(next).copied().unwrap_or(0) == 0 {
                    state.insert(next.clone(), 1);
                    on_path.insert(next.clone());
                    stack.push((next.clone(), 0));
                }
            } else {
                state.insert(node.clone(), 2);
                on_path.remove(&node);
                stack.pop();
            }
        }
    }
    errors.into_iter().map(Violation::new).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::test_helpers::goal_files;

    #[test]
    fn valid_goal_graph_passes() {
        let files = goal_files(&[
            (
                "prevent-scope-creep",
                "version: 1\nstatement: parent\nrefines:\n  - purpose\n",
            ),
            (
                "agent-knows-purpose",
                "version: 1\nstatement: leaf\nrefines:\n  - prevent-scope-creep\nresponsibility: software\n",
            ),
        ]);

        assert!(validate(&files).is_empty());
    }

    #[test]
    fn graph_unknown_refines_target_fails() {
        let files = goal_files(&[(
            "a-goal",
            "version: 1\nstatement: s\nrefines:\n  - missing-goal\nresponsibility: software\n",
        )]);

        let error = validate(&files)
            .iter()
            .map(|violation| violation.to_string())
            .collect::<Vec<_>>()
            .join("\n");

        assert!(
            error
                .to_string()
                .contains("refines unknown goal: missing-goal")
        );
    }

    #[test]
    // documu: verify terminal-goal-without-responsibility-is-error
    fn graph_terminal_goal_without_responsibility_fails() {
        let files = goal_files(&[(
            "a-goal",
            "version: 1\nstatement: s\nrefines:\n  - purpose\n",
        )]);

        let error = validate(&files)
            .iter()
            .map(|violation| violation.to_string())
            .collect::<Vec<_>>()
            .join("\n");

        assert!(
            error
                .to_string()
                .contains("terminal goal must have responsibility")
        );
    }

    #[test]
    // documu: verify intermediate-goal-with-responsibility-is-error
    fn graph_intermediate_goal_with_responsibility_fails() {
        let files = goal_files(&[
            (
                "parent-goal",
                "version: 1\nstatement: s\nrefines:\n  - purpose\nresponsibility: software\n",
            ),
            (
                "child-goal",
                "version: 1\nstatement: s\nrefines:\n  - parent-goal\nresponsibility: software\n",
            ),
        ]);

        let error = validate(&files)
            .iter()
            .map(|violation| violation.to_string())
            .collect::<Vec<_>>()
            .join("\n");

        assert!(
            error
                .to_string()
                .contains("intermediate goal must not have responsibility")
        );
    }

    #[test]
    // documu: verify refinement-cycle-is-error
    fn graph_cycle_fails() {
        let files = goal_files(&[
            ("goal-a", "version: 1\nstatement: s\nrefines:\n  - goal-b\n"),
            ("goal-b", "version: 1\nstatement: s\nrefines:\n  - goal-a\n"),
        ]);

        let error = validate(&files)
            .iter()
            .map(|violation| violation.to_string())
            .collect::<Vec<_>>()
            .join("\n");

        assert!(error.to_string().contains("cycle"));
    }

    #[test]
    fn graph_indirect_cycle_fails() {
        let files = goal_files(&[
            ("goal-a", "version: 1\nstatement: s\nrefines:\n  - goal-b\n"),
            ("goal-b", "version: 1\nstatement: s\nrefines:\n  - goal-c\n"),
            ("goal-c", "version: 1\nstatement: s\nrefines:\n  - goal-a\n"),
        ]);

        let error = validate(&files)
            .iter()
            .map(|violation| violation.to_string())
            .collect::<Vec<_>>()
            .join("\n");

        assert!(error.to_string().contains("cycle"));
    }

    #[test]
    fn graph_diamond_passes() {
        let files = goal_files(&[
            (
                "top-goal",
                "version: 1\nstatement: s\nrefines:\n  - purpose\n",
            ),
            (
                "mid-a",
                "version: 1\nstatement: s\nrefines:\n  - top-goal\n",
            ),
            (
                "mid-b",
                "version: 1\nstatement: s\nrefines:\n  - top-goal\n",
            ),
            (
                "shared-leaf",
                "version: 1\nstatement: s\nrefines:\n  - mid-a\n  - mid-b\nresponsibility: ai-agent\n",
            ),
        ]);

        assert!(validate(&files).is_empty());
    }

    #[test]
    fn graph_duplicate_refines_fails() {
        let files = goal_files(&[(
            "a-goal",
            "version: 1\nstatement: s\nrefines:\n  - purpose\n  - purpose\nresponsibility: software\n",
        )]);

        let error = validate(&files)
            .iter()
            .map(|violation| violation.to_string())
            .collect::<Vec<_>>()
            .join("\n");

        assert!(error.to_string().contains("duplicate refines target"));
    }

    #[test]
    fn graph_invalid_filename_fails() {
        let files = goal_files(&[(
            "Invalid_Name",
            "version: 1\nstatement: s\nrefines:\n  - purpose\nresponsibility: software\n",
        )]);

        let error = validate(&files)
            .iter()
            .map(|violation| violation.to_string())
            .collect::<Vec<_>>()
            .join("\n");

        assert!(error.to_string().contains("lowercase"));
    }

    #[test]
    fn graph_multi_parent_leaf_passes() {
        let files = goal_files(&[
            (
                "parent-one",
                "version: 1\nstatement: s\nrefines:\n  - purpose\n",
            ),
            (
                "parent-two",
                "version: 1\nstatement: s\nrefines:\n  - purpose\n",
            ),
            (
                "shared",
                "version: 1\nstatement: s\nrefines:\n  - parent-one\n  - parent-two\nresponsibility: human\n",
            ),
        ]);

        assert!(validate(&files).is_empty());
    }
}
