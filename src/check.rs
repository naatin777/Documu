use crate::config::load_config;
use crate::docs::{DOCUMENT_TYPES, DocumentLocation, SemanticValidate};
use crate::id::{GoalId, RequirementId};
use jsonschema::paths::Location;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub fn run() -> io::Result<()> {
    let project_dir = std::env::current_dir()?;
    let config = load_config(&project_dir)?;
    let docs_dir = project_dir.join(&config.docs_dir);
    let mut errors = Vec::new();
    let mut clean_dirs: BTreeMap<&str, Vec<(PathBuf, Value)>> = BTreeMap::new();
    for document in DOCUMENT_TYPES {
        match document.location {
            DocumentLocation::File(file_name) => {
                let path = docs_dir.join(file_name);
                if let Err(error) = check_file(&path, &document) {
                    errors.push(error);
                }
            }
            DocumentLocation::Dir(dir_name) => {
                let dir = docs_dir.join(dir_name);
                if dir.is_dir() {
                    let mut instances = Vec::new();
                    let error_count_before = errors.len();
                    for path in yaml_files(&dir)? {
                        match check_file(&path, &document) {
                            Ok(instance) => instances.push((path, instance)),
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
    if let (Some(requirements), Some(goals)) = (
        clean_dirs.get(crate::docs::REQUIREMENTS_DIR_NAME),
        clean_dirs.get(crate::docs::GOALS_DIR_NAME),
    ) {
        match GoalGraph::build(goals) {
            Ok(graph) => {
                if let Err(error) = validate_requirements_links(requirements, &graph) {
                    errors.push(error);
                }
            }
            Err(error) => errors.push(error),
        }
    }
    for message in crate::verify_scan::scan_target_errors(&project_dir, &config.verify) {
        errors.push(io::Error::new(io::ErrorKind::InvalidData, message));
    }
    if crate::verify_scan::has_scan_targets(&config.verify)
        && let Some(requirements) = clean_dirs.get(crate::docs::REQUIREMENTS_DIR_NAME)
    {
        let ids: BTreeSet<RequirementId> = requirements
            .iter()
            .filter_map(|(path, _)| RequirementId::parse(&file_id(path)))
            .collect();
        match crate::verify_scan::scan_project(&project_dir, &config.verify) {
            Ok(references) => {
                if let Err(error) = validate_verify_references(&ids, &references) {
                    errors.push(error);
                }
            }
            Err(error) => errors.push(error),
        }
    }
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

fn yaml_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut paths = fs::read_dir(dir)?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "yml"))
        .collect::<Vec<_>>();
    paths.sort();
    Ok(paths)
}

fn check_file(path: &Path, document: &crate::docs::DocumentType) -> io::Result<Value> {
    let content = fs::read_to_string(path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("{} not found", path.display()),
            )
        } else {
            error
        }
    })?;
    if content.trim().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{} is empty", path.display()),
        ));
    }
    let instance = validate_content(&content, document.schema_yaml, document.semantic_validate)
        .map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("{} is invalid\n{}", path.display(), error),
            )
        })?;
    println!("{}: valid", path.display());
    Ok(instance)
}

fn validate_content(
    content: &str,
    schema_yaml: &str,
    semantic_validate: Option<SemanticValidate>,
) -> io::Result<Value> {
    let instance = validate_document(content, schema_yaml)?;
    if let Some(validate) = semantic_validate {
        validate(&instance)?;
    }
    Ok(instance)
}

fn validate_document(content: &str, schema_yaml: &str) -> io::Result<Value> {
    let instance: Value = parse_yaml(content)?;
    let schema: Value = parse_yaml(schema_yaml)?;
    let validator = jsonschema::validator_for(&schema)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;

    let errors = validator
        .iter_errors(&instance)
        .map(|error| {
            let path = error.instance_path();
            if path.is_empty() {
                error.to_string()
            } else {
                format!("{path}: {error}")
            }
        })
        .collect::<Vec<_>>();
    if errors.is_empty() {
        Ok(instance)
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            errors.join("\n"),
        ))
    }
}

fn file_id(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn invalid_data_errors(header: &str, errors: Vec<String>) -> io::Result<()> {
    if errors.is_empty() {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{header}\n{}", errors.join("\n")),
        ))
    }
}

fn parse_instance<T: serde::de::DeserializeOwned>(instance: &Value) -> io::Result<T> {
    serde_json::from_value(instance.clone())
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))
}

#[derive(Deserialize)]
struct Goal {
    refines: Vec<String>,
    responsibility: Option<String>,
}

#[derive(Deserialize)]
struct Requirement {
    realizes: Vec<String>,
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

struct GoalGraph {
    goals: BTreeMap<GoalId, Goal>,
    children: BTreeMap<GoalId, Vec<GoalId>>,
}

impl GoalGraph {
    fn build(instances: &[(PathBuf, Value)]) -> io::Result<Self> {
        let mut goals = BTreeMap::new();
        for (path, instance) in instances {
            let goal = parse_instance::<Goal>(instance)?;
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

    fn is_terminal(&self, id: &GoalId) -> bool {
        self.children.get(id).is_none_or(|list| list.is_empty())
    }
}

pub(crate) fn validate_goals_graph(instances: &[(PathBuf, Value)]) -> io::Result<()> {
    let mut errors = Vec::new();
    for (path, _) in instances {
        if GoalId::parse(&file_id(path)).is_none() {
            errors.push(format!(
                "{}: goal filename must be lowercase letters, digits, and hyphens, such as prevent-scope-creep.yml",
                path.display()
            ));
        }
    }
    let graph = GoalGraph::build(instances)?;
    for (id, goal) in &graph.goals {
        let mut seen = BTreeSet::new();
        for target in &goal.refines {
            if !seen.insert(target.clone()) {
                errors.push(format!("{id}: duplicate refines target: {target}"));
            }
            let known = match RefinesTarget::parse(target) {
                Some(RefinesTarget::Purpose) => true,
                Some(RefinesTarget::Goal(target_id)) => graph.goals.contains_key(&target_id),
                None => false,
            };
            if !known {
                errors.push(format!("{id}: refines unknown goal: {target}"));
            }
        }
    }
    errors.extend(cycle_errors(&graph));
    for (id, goal) in &graph.goals {
        match (graph.is_terminal(id), &goal.responsibility) {
            (false, Some(_)) => errors.push(format!(
                "{id}: intermediate goal must not have responsibility because it is refined by other goals"
            )),
            (true, None) => errors.push(format!(
                "{id}: terminal goal must have responsibility because no other goal refines it"
            )),
            _ => {}
        }
    }
    invalid_data_errors("goals are invalid", errors)
}

fn cycle_errors(graph: &GoalGraph) -> Vec<String> {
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
    errors.into_iter().collect()
}

pub(crate) fn validate_requirement_files(instances: &[(PathBuf, Value)]) -> io::Result<()> {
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

fn validate_requirements_links(
    requirements: &[(PathBuf, Value)],
    graph: &GoalGraph,
) -> io::Result<()> {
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

fn validate_verify_references(
    requirement_ids: &BTreeSet<RequirementId>,
    references: &[crate::verify_scan::VerifyReference],
) -> io::Result<()> {
    let mut errors = Vec::new();
    for reference in references {
        if !requirement_ids.contains(&reference.requirement_id) {
            errors.push(format!(
                "{}:{}: verify reference targets unknown requirement: {}",
                reference.path.display(),
                reference.line,
                reference.requirement_id
            ));
        }
    }
    let referenced: BTreeSet<&str> = references
        .iter()
        .map(|reference| reference.requirement_id.as_str())
        .collect();
    for id in requirement_ids {
        if !referenced.contains(id.as_str()) {
            errors.push(format!("{id}: requirement has no verify reference"));
        }
    }
    invalid_data_errors("verify references are invalid", errors)
}

pub(crate) fn validate_glossary_uniqueness(instance: &Value) -> io::Result<()> {
    let Some(terms) = instance.get("terms").and_then(Value::as_array) else {
        return Ok(());
    };
    let terms_location = Location::new().join("terms");
    let mut errors = duplicate_term_errors(terms, &terms_location, "term name");
    for (index, entry) in terms.iter().enumerate() {
        if let Some(avoid_terms) = entry.get("avoid_terms").and_then(Value::as_array) {
            errors.extend(duplicate_term_errors(
                avoid_terms,
                &terms_location.join(index).join("avoid_terms"),
                "avoid term",
            ));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            errors.join("\n"),
        ))
    }
}

fn duplicate_term_errors(
    entries: &[Value],
    location: &Location,
    duplicate_kind: &str,
) -> Vec<String> {
    let mut seen = BTreeMap::new();
    entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            let term = entry.get("term").and_then(Value::as_str)?;
            let path = location.join(index).join("term");
            if let Some(first_path) = seen.get(term) {
                Some(format!(
                    "duplicate {duplicate_kind} at {path}: {term} (first defined at {first_path})"
                ))
            } else {
                seen.insert(term, path);
                None
            }
        })
        .collect()
}

fn parse_yaml(content: &str) -> io::Result<Value> {
    serde_saphyr::from_str_with_options(
        content,
        serde_saphyr::options! {
            strict_booleans: true,
            underscored_numbers_as_strings: true,
        },
    )
    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::docs::{
        ADR_SCHEMA_YAML, GLOSSARY_SCHEMA_YAML, GOALS_SCHEMA_YAML, PURPOSE_SCHEMA_YAML,
        REQUIREMENTS_SCHEMA_YAML,
    };

    const VALID_PURPOSE: &str = "version: 1\nsummary: sum\naudience: aud\nproblem:\n  failures:\n    - fail\n  root_cause: cause\n  existing_limits:\n    - approach: app\n      limitation: lim\ntarget:\n  change: ch\n  criteria:\n    - crit\nnon_goals:\n    - ng\n";
    const VALID_GLOSSARY: &str = "version: 1\nterms:\n  - term: Documu\n    definition: CLI tool\n";
    const VALID_ADR: &str = "version: 1\ntitle: YAML over Markdown\ncontext: need structure\ndecision: use YAML\nconsequences:\n  positive:\n    - validatable\n  negative:\n    - verbose\nalternatives:\n  - alternative: Markdown\n    reason: no schema\n";

    fn validate_purpose(content: &str) -> io::Result<()> {
        validate_content(content, PURPOSE_SCHEMA_YAML, None).map(|_| ())
    }

    fn validate_glossary(content: &str) -> io::Result<()> {
        validate_content(
            content,
            GLOSSARY_SCHEMA_YAML,
            Some(validate_glossary_uniqueness),
        )
        .map(|_| ())
    }

    fn validate_adr(content: &str) -> io::Result<()> {
        validate_content(content, ADR_SCHEMA_YAML, None).map(|_| ())
    }

    fn validate_goal(content: &str) -> io::Result<()> {
        validate_content(content, GOALS_SCHEMA_YAML, None).map(|_| ())
    }

    fn goal_files(entries: &[(&str, &str)]) -> Vec<(PathBuf, Value)> {
        entries
            .iter()
            .map(|(name, content)| {
                let instance = validate_document(content, GOALS_SCHEMA_YAML).unwrap();
                (PathBuf::from(format!("{name}.yml")), instance)
            })
            .collect()
    }

    const VALID_REQUIREMENT: &str = "version: 1\nstatement: Unknown references are reported as errors\nrealizes:\n  - leaf-goal\nfit_criterion:\n  - given: a goal file references missing-goal\n    when: running documu check\n    then: the error output names missing-goal\n";

    fn validate_requirement(content: &str) -> io::Result<()> {
        validate_content(content, REQUIREMENTS_SCHEMA_YAML, None).map(|_| ())
    }

    fn goal_graph(instances: &[(PathBuf, Value)]) -> GoalGraph {
        GoalGraph::build(instances).unwrap()
    }

    fn requirement_files(entries: &[(&str, &str)]) -> Vec<(PathBuf, Value)> {
        entries
            .iter()
            .map(|(name, content)| {
                let instance = validate_document(content, REQUIREMENTS_SCHEMA_YAML).unwrap();
                (PathBuf::from(format!("{name}.yml")), instance)
            })
            .collect()
    }

    fn software_leaf_goals() -> Vec<(PathBuf, Value)> {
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

    #[test]
    fn valid_purpose_passes() {
        validate_purpose(VALID_PURPOSE).unwrap();
    }

    #[test]
    // documu: verify invalid-document-structure-is-error
    fn missing_required_purpose_field_fails() {
        let missing_audience = VALID_PURPOSE.replace("audience: aud\n", "");

        let error = validate_purpose(&missing_audience).unwrap_err();

        // ルート直下のエラーではinstance pathを省略する
        assert_eq!(error.to_string(), "\"audience\" is a required property");
    }

    #[test]
    fn empty_purpose_content_fails() {
        assert!(validate_purpose("").is_err());
    }

    #[test]
    fn purpose_open_questions_is_optional() {
        // VALID_PURPOSEにはopen_questionsがない
        validate_purpose(VALID_PURPOSE).unwrap();

        let with_questions = VALID_PURPOSE.to_string() + "open_questions:\n  - q\n";
        validate_purpose(&with_questions).unwrap();
    }

    #[test]
    fn empty_purpose_open_questions_fails() {
        let empty_questions = VALID_PURPOSE.to_string() + "open_questions: []\n";

        assert!(validate_purpose(&empty_questions).is_err());
    }

    #[test]
    fn unknown_purpose_top_level_field_fails() {
        let unknown = VALID_PURPOSE.to_string() + "unknown_field: x\n";

        assert!(validate_purpose(&unknown).is_err());
    }

    #[test]
    fn wrong_purpose_version_fails() {
        let wrong = VALID_PURPOSE.replace("version: 1", "version: 2");

        assert!(validate_purpose(&wrong).is_err());
    }

    #[test]
    fn blank_purpose_string_fails() {
        let blank = VALID_PURPOSE.replace("summary: sum", "summary: ' '");

        assert!(validate_purpose(&blank).is_err());
    }

    #[test]
    fn valid_glossary_passes() {
        validate_glossary(VALID_GLOSSARY).unwrap();
    }

    #[test]
    fn glossary_with_avoid_terms_passes() {
        let with_avoid_terms = "version: 1\nterms:\n  - term: check\n    definition: command\n    avoid_terms:\n      - term: validate\n        reason: too narrow\n";

        validate_glossary(with_avoid_terms).unwrap();
    }

    #[test]
    fn yaml_11_boolean_spellings_are_strings() {
        for spelling in ["y", "n", "yes", "no", "on", "off"] {
            let value = parse_yaml(&format!("value: {spelling}\n")).unwrap();

            assert_eq!(value["value"], Value::String(spelling.to_string()));
        }
    }

    #[test]
    fn yaml_12_boolean_spellings_are_booleans() {
        for spelling in ["true", "True", "TRUE", "false", "False", "FALSE"] {
            let value = parse_yaml(&format!("value: {spelling}\n")).unwrap();
            let expected = spelling.eq_ignore_ascii_case("true");

            assert_eq!(value["value"], Value::Bool(expected));
        }
    }

    #[test]
    fn underscored_numbers_are_strings() {
        let value = parse_yaml("value: 1_000\n").unwrap();

        assert_eq!(value["value"], Value::String("1_000".to_string()));
    }

    #[test]
    fn plain_numbers_are_numbers() {
        let value = parse_yaml("value: 1000\n").unwrap();

        assert_eq!(value["value"], Value::from(1000));
    }

    #[test]
    fn empty_glossary_content_fails() {
        assert!(validate_glossary("").is_err());
    }

    #[test]
    fn missing_glossary_terms_fails() {
        assert!(validate_glossary("version: 1\n").is_err());
    }

    #[test]
    fn empty_glossary_terms_passes() {
        validate_glossary("version: 1\nterms: []\n").unwrap();
    }

    #[test]
    fn term_without_definition_fails() {
        let missing_definition = "version: 1\nterms:\n  - term: Documu\n";

        let error = validate_glossary(missing_definition).unwrap_err();

        assert!(error.to_string().contains("definition"));
    }

    #[test]
    fn term_with_scalar_value_fails() {
        let scalar_term = "version: 1\nterms:\n  - Documu\n";

        assert!(validate_glossary(scalar_term).is_err());
    }

    #[test]
    fn unknown_term_field_fails() {
        let unknown = VALID_GLOSSARY.replace(
            "    definition: CLI tool\n",
            "    definition: CLI tool\n    unknown: x\n",
        );

        assert!(validate_glossary(&unknown).is_err());
    }

    #[test]
    fn blank_term_name_fails() {
        let blank_term = "version: 1\nterms:\n  - term: ' '\n    definition: x\n";

        assert!(validate_glossary(blank_term).is_err());
    }

    #[test]
    fn empty_avoid_terms_fails() {
        let empty_avoid_terms = VALID_GLOSSARY.replace(
            "    definition: CLI tool\n",
            "    definition: CLI tool\n    avoid_terms: []\n",
        );

        assert!(validate_glossary(&empty_avoid_terms).is_err());
    }

    #[test]
    fn blank_avoid_term_reason_fails() {
        let blank_reason = VALID_GLOSSARY.replace(
            "    definition: CLI tool\n",
            "    definition: CLI tool\n    avoid_terms:\n      - term: old\n        reason: ' '\n",
        );

        assert!(validate_glossary(&blank_reason).is_err());
    }

    #[test]
    fn boolean_avoid_term_fails() {
        let boolean_avoid_term = "version: 1\nterms:\n  - term: check\n    definition: command\n    avoid_terms:\n      - term: true\n        reason: confusing\n";

        assert!(validate_glossary(boolean_avoid_term).is_err());
    }

    #[test]
    fn duplicate_avoid_terms_fail() {
        let duplicate_avoid_terms = "version: 1\nterms:\n  - term: check\n    definition: command\n    avoid_terms:\n      - term: validate\n        reason: one\n      - term: validate\n        reason: two\n";

        let error = validate_glossary(duplicate_avoid_terms).unwrap_err();

        assert!(
            error
                .to_string()
                .contains("duplicate avoid term at /terms/0/avoid_terms/1/term: validate")
        );
    }

    #[test]
    fn mapping_glossary_terms_fail() {
        let mapping_terms = "version: 1\nterms:\n  Documu:\n    definition: CLI tool\n";

        assert!(validate_glossary(mapping_terms).is_err());
    }

    #[test]
    fn boolean_term_name_fails() {
        let boolean_term = "version: 1\nterms:\n  - term: true\n    definition: x\n";

        assert!(validate_glossary(boolean_term).is_err());
    }

    #[test]
    // documu: verify duplicate-glossary-term-is-error
    fn duplicate_term_names_fail() {
        let duplicate_terms = "version: 1\nterms:\n  - term: Documu\n    definition: one\n  - term: Documu\n    definition: two\n";

        let error = validate_glossary(duplicate_terms).unwrap_err();

        assert!(
            error
                .to_string()
                .contains("duplicate term name at /terms/1/term: Documu")
        );
    }

    #[test]
    fn wrong_glossary_version_fails() {
        let wrong = VALID_GLOSSARY.replace("version: 1", "version: 2");

        assert!(validate_glossary(&wrong).is_err());
    }

    #[test]
    fn valid_adr_passes() {
        validate_adr(VALID_ADR).unwrap();
    }

    #[test]
    fn adr_superseded_by_is_optional() {
        validate_adr(VALID_ADR).unwrap();

        let superseded = VALID_ADR.to_string() + "superseded_by: 2026-01-15-use-toml\n";
        validate_adr(&superseded).unwrap();
    }

    #[test]
    fn missing_adr_alternatives_fails() {
        let missing = VALID_ADR.replace(
            "alternatives:\n  - alternative: Markdown\n    reason: no schema\n",
            "",
        );

        let error = validate_adr(&missing).unwrap_err();

        assert!(error.to_string().contains("alternatives"));
    }

    #[test]
    fn empty_adr_alternatives_fails() {
        let empty = VALID_ADR.replace(
            "alternatives:\n  - alternative: Markdown\n    reason: no schema\n",
            "alternatives: []\n",
        );

        assert!(validate_adr(&empty).is_err());
    }

    #[test]
    fn empty_adr_negative_fails() {
        let empty = VALID_ADR.replace("    - verbose\n", "");

        assert!(validate_adr(&empty).is_err());
    }

    #[test]
    fn missing_adr_consequences_fails() {
        let missing = VALID_ADR.replace(
            "consequences:\n  positive:\n    - validatable\n  negative:\n    - verbose\n",
            "",
        );

        assert!(validate_adr(&missing).is_err());
    }

    #[test]
    fn wrong_adr_version_fails() {
        let wrong = VALID_ADR.replace("version: 1", "version: 2");

        assert!(validate_adr(&wrong).is_err());
    }

    #[test]
    fn blank_adr_decision_fails() {
        let blank = VALID_ADR.replace("decision: use YAML", "decision: \" \"");

        assert!(validate_adr(&blank).is_err());
    }

    #[test]
    fn yaml_files_filters_and_sorts() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("2025-11-30-b.yml"), "").unwrap();
        fs::write(dir.path().join("2025-11-29-a.yml"), "").unwrap();
        fs::write(dir.path().join("notes.md"), "").unwrap();
        fs::write(dir.path().join("no-extension"), "").unwrap();

        let files = yaml_files(dir.path()).unwrap();

        assert_eq!(
            files,
            vec![
                dir.path().join("2025-11-29-a.yml"),
                dir.path().join("2025-11-30-b.yml"),
            ]
        );
    }

    const VALID_GOAL: &str = "version: 1\nstatement: Invalid references are detected\nrefines:\n  - purpose\nresponsibility: software\n";

    #[test]
    fn valid_goal_passes() {
        validate_goal(VALID_GOAL).unwrap();
    }

    #[test]
    fn goal_without_refines_fails() {
        let missing = "version: 1\nstatement: s\n";

        assert!(validate_goal(missing).is_err());
    }

    #[test]
    fn goal_with_empty_refines_fails() {
        let empty = "version: 1\nstatement: s\nrefines: []\n";

        assert!(validate_goal(empty).is_err());
    }

    #[test]
    fn goal_without_statement_fails() {
        let missing = "version: 1\nrefines:\n  - purpose\n";

        assert!(validate_goal(missing).is_err());
    }

    #[test]
    fn goal_with_unknown_field_fails() {
        let unknown = VALID_GOAL.to_string() + "unknown: x\n";

        assert!(validate_goal(&unknown).is_err());
    }

    #[test]
    fn goal_non_goals_is_optional() {
        validate_goal(VALID_GOAL).unwrap();

        let with_non_goals = VALID_GOAL.to_string() + "non_goals:\n  - executing documents\n";
        validate_goal(&with_non_goals).unwrap();
    }

    #[test]
    fn goal_with_empty_non_goals_fails() {
        let empty = VALID_GOAL.to_string() + "non_goals: []\n";

        assert!(validate_goal(&empty).is_err());
    }

    #[test]
    fn goal_with_blank_non_goal_fails() {
        let blank = VALID_GOAL.to_string() + "non_goals:\n  - ' '\n";

        assert!(validate_goal(&blank).is_err());
    }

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

        validate_goals_graph(&files).unwrap();
    }

    #[test]
    fn graph_unknown_refines_target_fails() {
        let files = goal_files(&[(
            "a-goal",
            "version: 1\nstatement: s\nrefines:\n  - missing-goal\nresponsibility: software\n",
        )]);

        let error = validate_goals_graph(&files).unwrap_err();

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

        let error = validate_goals_graph(&files).unwrap_err();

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

        let error = validate_goals_graph(&files).unwrap_err();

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

        let error = validate_goals_graph(&files).unwrap_err();

        assert!(error.to_string().contains("cycle"));
    }

    #[test]
    fn graph_indirect_cycle_fails() {
        let files = goal_files(&[
            ("goal-a", "version: 1\nstatement: s\nrefines:\n  - goal-b\n"),
            ("goal-b", "version: 1\nstatement: s\nrefines:\n  - goal-c\n"),
            ("goal-c", "version: 1\nstatement: s\nrefines:\n  - goal-a\n"),
        ]);

        let error = validate_goals_graph(&files).unwrap_err();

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

        validate_goals_graph(&files).unwrap();
    }

    #[test]
    fn graph_duplicate_refines_fails() {
        let files = goal_files(&[(
            "a-goal",
            "version: 1\nstatement: s\nrefines:\n  - purpose\n  - purpose\nresponsibility: software\n",
        )]);

        let error = validate_goals_graph(&files).unwrap_err();

        assert!(error.to_string().contains("duplicate refines target"));
    }

    #[test]
    fn graph_invalid_filename_fails() {
        let files = goal_files(&[(
            "Invalid_Name",
            "version: 1\nstatement: s\nrefines:\n  - purpose\nresponsibility: software\n",
        )]);

        let error = validate_goals_graph(&files).unwrap_err();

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

        validate_goals_graph(&files).unwrap();
    }

    #[test]
    fn valid_requirement_passes() {
        validate_requirement(VALID_REQUIREMENT).unwrap();
    }

    #[test]
    fn requirement_without_fit_criterion_fails() {
        let missing = VALID_REQUIREMENT.replace(
            "fit_criterion:\n  - given: a goal file references missing-goal\n    when: running documu check\n    then: the error output names missing-goal\n",
            "",
        );

        let error = validate_requirement(&missing).unwrap_err();

        assert!(error.to_string().contains("fit_criterion"));
    }

    #[test]
    fn requirement_scenario_without_given_fails() {
        let missing_given = VALID_REQUIREMENT.replace(
            "  - given: a goal file references missing-goal\n    when:",
            "  - when:",
        );

        assert!(validate_requirement(&missing_given).is_err());
    }

    #[test]
    fn requirement_scenario_without_then_fails() {
        let missing_then =
            VALID_REQUIREMENT.replace("    then: the error output names missing-goal\n", "");

        assert!(validate_requirement(&missing_then).is_err());
    }

    #[test]
    fn requirement_scenario_without_when_passes() {
        let no_when = VALID_REQUIREMENT.replace("    when: running documu check\n", "");

        validate_requirement(&no_when).unwrap();
    }

    #[test]
    fn requirement_scenario_with_unknown_field_fails() {
        let unknown = VALID_REQUIREMENT.replace(
            "    then: the error output names missing-goal\n",
            "    then: the error output names missing-goal\n    unknown: x\n",
        );

        assert!(validate_requirement(&unknown).is_err());
    }

    #[test]
    fn requirement_with_empty_fit_criterion_fails() {
        let empty = VALID_REQUIREMENT.replace(
            "fit_criterion:\n  - given: a goal file references missing-goal\n    when: running documu check\n    then: the error output names missing-goal\n",
            "fit_criterion: []\n",
        );

        assert!(validate_requirement(&empty).is_err());
    }

    #[test]
    fn requirement_without_realizes_fails() {
        let missing = VALID_REQUIREMENT.replace("realizes:\n  - leaf-goal\n", "");

        assert!(validate_requirement(&missing).is_err());
    }

    #[test]
    fn requirement_with_empty_realizes_fails() {
        let empty = VALID_REQUIREMENT.replace("realizes:\n  - leaf-goal\n", "realizes: []\n");

        assert!(validate_requirement(&empty).is_err());
    }

    #[test]
    fn requirement_with_unknown_field_fails() {
        let unknown = VALID_REQUIREMENT.to_string() + "unknown: x\n";

        assert!(validate_requirement(&unknown).is_err());
    }

    #[test]
    fn requirement_without_statement_fails() {
        let missing =
            VALID_REQUIREMENT.replace("statement: Unknown references are reported as errors\n", "");

        assert!(validate_requirement(&missing).is_err());
    }

    #[test]
    fn requirement_links_to_software_leaf_pass() {
        let goals = software_leaf_goals();
        let requirements = requirement_files(&[("a-requirement", VALID_REQUIREMENT)]);

        validate_requirements_links(&requirements, &goal_graph(&goals)).unwrap();
    }

    #[test]
    fn requirement_realizes_unknown_goal_fails() {
        let goals = software_leaf_goals();
        let requirements = requirement_files(&[(
            "a-requirement",
            &VALID_REQUIREMENT.replace("leaf-goal", "missing-goal"),
        )]);

        let error = validate_requirements_links(&requirements, &goal_graph(&goals)).unwrap_err();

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

        let error = validate_requirements_links(&requirements, &goal_graph(&goals)).unwrap_err();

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

        let error = validate_requirements_links(&requirements, &goal_graph(&goals)).unwrap_err();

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

        let error = validate_requirements_links(&requirements, &goal_graph(&goals)).unwrap_err();

        assert!(
            error
                .to_string()
                .contains("duplicate realizes target: leaf-goal")
        );
    }

    #[test]
    fn requirement_invalid_filename_fails() {
        let requirements = requirement_files(&[("Invalid_Name", VALID_REQUIREMENT)]);

        let error = validate_requirement_files(&requirements).unwrap_err();

        assert!(error.to_string().contains("lowercase"));
    }

    #[test]
    fn requirement_valid_filenames_pass() {
        let requirements = requirement_files(&[("a-requirement", VALID_REQUIREMENT)]);

        validate_requirement_files(&requirements).unwrap();
    }
}
