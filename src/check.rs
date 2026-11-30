use crate::config::load_config;
use crate::docs::{DOCUMENT_TYPES, DocumentLocation, SemanticValidate};
use jsonschema::paths::Location;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub fn run() -> io::Result<()> {
    let project_dir = std::env::current_dir()?;
    let config = load_config(&project_dir)?;
    let docs_dir = project_dir.join(&config.docs_dir);
    let mut errors = Vec::new();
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
                    for path in yaml_files(&dir)? {
                        if let Err(error) = check_file(&path, &document) {
                            errors.push(error);
                        }
                    }
                }
            }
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

fn check_file(path: &Path, document: &crate::docs::DocumentType) -> io::Result<()> {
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
    validate_content(&content, document.schema_yaml, document.semantic_validate).map_err(
        |error| {
            io::Error::new(
                error.kind(),
                format!("{} is invalid\n{}", path.display(), error),
            )
        },
    )?;
    println!("{}: valid", path.display());
    Ok(())
}

fn validate_content(
    content: &str,
    schema_yaml: &str,
    semantic_validate: Option<SemanticValidate>,
) -> io::Result<()> {
    let instance = validate_document(content, schema_yaml)?;
    if let Some(validate) = semantic_validate {
        validate(&instance)?;
    }
    Ok(())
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
    use crate::docs::{ADR_SCHEMA_YAML, GLOSSARY_SCHEMA_YAML, PURPOSE_SCHEMA_YAML};

    const VALID_PURPOSE: &str = "version: 1\nsummary: sum\naudience: aud\nproblem:\n  failures:\n    - fail\n  root_cause: cause\n  existing_limits:\n    - approach: app\n      limitation: lim\ntarget:\n  change: ch\n  criteria:\n    - crit\nnon_goals:\n    - ng\n";
    const VALID_GLOSSARY: &str = "version: 1\nterms:\n  - term: Documu\n    definition: CLI tool\n";
    const VALID_ADR: &str = "version: 1\ntitle: YAML over Markdown\ncontext: need structure\ndecision: use YAML\nconsequences:\n  positive:\n    - validatable\n  negative:\n    - verbose\nalternatives:\n  - alternative: Markdown\n    reason: no schema\n";

    fn validate_purpose(content: &str) -> io::Result<()> {
        validate_content(content, PURPOSE_SCHEMA_YAML, None)
    }

    fn validate_glossary(content: &str) -> io::Result<()> {
        validate_content(
            content,
            GLOSSARY_SCHEMA_YAML,
            Some(validate_glossary_uniqueness),
        )
    }

    fn validate_adr(content: &str) -> io::Result<()> {
        validate_content(content, ADR_SCHEMA_YAML, None)
    }

    #[test]
    fn valid_purpose_passes() {
        validate_purpose(VALID_PURPOSE).unwrap();
    }

    #[test]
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
}
