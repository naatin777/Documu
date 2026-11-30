use crate::config::load_config;
use crate::docs::{DOCUMENT_TYPES, GLOSSARY_FILE_NAME};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

pub fn run() -> io::Result<()> {
    let project_dir = std::env::current_dir()?;
    let config = load_config(&project_dir)?;
    let mut errors = Vec::new();
    for document in DOCUMENT_TYPES {
        if let Err(error) = check_document(
            &project_dir,
            &config.docs_dir,
            document.file_name,
            document.schema_yaml,
        ) {
            errors.push(error);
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

fn check_document(
    project_dir: &Path,
    docs_dir: &str,
    file_name: &str,
    schema_yaml: &str,
) -> io::Result<()> {
    let path = project_dir.join(docs_dir).join(file_name);
    let content = fs::read_to_string(&path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("{} not found", path.display()),
            )
        } else {
            error
        }
    })?;
    validate_content(file_name, &content, schema_yaml).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("{} is invalid\n{}", path.display(), error),
        )
    })?;
    println!("{}: valid", path.display());
    Ok(())
}

fn validate_content(file_name: &str, content: &str, schema_yaml: &str) -> io::Result<()> {
    let instance = validate_document(content, schema_yaml)?;
    if file_name == GLOSSARY_FILE_NAME {
        validate_glossary_uniqueness(&instance)?;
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
        .map(|error| format!("{}: {}", error.instance_path(), error))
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

fn validate_glossary_uniqueness(instance: &Value) -> io::Result<()> {
    let Some(terms) = instance.get("terms").and_then(Value::as_array) else {
        return Ok(());
    };
    let mut seen = BTreeMap::new();
    let mut errors = Vec::new();
    for (index, entry) in terms.iter().enumerate() {
        if let Some(term) = entry.get("term").and_then(Value::as_str) {
            if let Some(first_index) = seen.get(term) {
                errors.push(format!(
                    "duplicate term name at /terms/{index}/term: {term} (first defined at /terms/{first_index}/term)"
                ));
            } else {
                seen.insert(term, index);
            }
        }
        if let Some(avoid_terms) = entry.get("avoid_terms").and_then(Value::as_array) {
            let mut seen_avoid_terms = BTreeMap::new();
            for (avoid_index, avoid_term) in avoid_terms.iter().enumerate() {
                let Some(term) = avoid_term.get("term").and_then(Value::as_str) else {
                    continue;
                };
                if let Some(first_index) = seen_avoid_terms.get(term) {
                    errors.push(format!(
                        "duplicate avoid term at /terms/{index}/avoid_terms/{avoid_index}/term: {term} (first defined at /terms/{index}/avoid_terms/{first_index}/term)"
                    ));
                } else {
                    seen_avoid_terms.insert(term, avoid_index);
                }
            }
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
    use crate::docs::{GLOSSARY_SCHEMA_YAML, PURPOSE_SCHEMA_YAML};

    const VALID_PURPOSE: &str = "version: 1\nsummary: sum\naudience: aud\nproblem:\n  failures:\n    - fail\n  root_cause: cause\n  existing_limits:\n    - approach: app\n      limitation: lim\ntarget:\n  change: ch\n  criteria:\n    - crit\nnon_goals:\n    - ng\n";
    const VALID_GLOSSARY: &str = "version: 1\nterms:\n  - term: Documu\n    definition: CLI tool\n";

    fn validate_purpose(content: &str) -> io::Result<()> {
        validate_content("purpose.yml", content, PURPOSE_SCHEMA_YAML)
    }

    fn validate_glossary(content: &str) -> io::Result<()> {
        validate_content(GLOSSARY_FILE_NAME, content, GLOSSARY_SCHEMA_YAML)
    }

    #[test]
    fn valid_purpose_passes() {
        validate_purpose(VALID_PURPOSE).unwrap();
    }

    #[test]
    fn missing_required_purpose_field_fails() {
        let missing_audience = VALID_PURPOSE.replace("audience: aud\n", "");

        let error = validate_purpose(&missing_audience).unwrap_err();

        assert!(error.to_string().contains("audience"));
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
}
