use crate::config::load_config;
use serde_json::Value;
use std::fs;
use std::io;

const PURPOSE_SCHEMA_YAML: &str = include_str!("../schemas/purpose.schema.yaml");

pub fn run() -> io::Result<()> {
    let dir = std::env::current_dir()?;
    let config = load_config(&dir)?;
    let purpose_path = dir.join(&config.docs_dir).join("purpose.yml");
    let content = fs::read_to_string(&purpose_path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("{} not found", purpose_path.display()),
            )
        } else {
            error
        }
    })?;
    validate_purpose(&content).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("{} is invalid\n{}", purpose_path.display(), error),
        )
    })?;
    println!("{}: valid", purpose_path.display());
    Ok(())
}

fn validate_purpose(content: &str) -> io::Result<()> {
    let instance: Value = parse_yaml(content)?;
    let schema: Value = parse_yaml(PURPOSE_SCHEMA_YAML)?;
    let validator = jsonschema::validator_for(&schema)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;

    let errors = validator
        .iter_errors(&instance)
        .map(|error| format!("{}: {}", error.instance_path(), error))
        .collect::<Vec<_>>();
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

    const VALID: &str = "version: 1\nsummary: sum\naudience: aud\nproblem:\n  failures:\n    - fail\n  root_cause: cause\n  existing_limits:\n    - approach: app\n      limitation: lim\ntarget:\n  change: ch\n  criteria:\n    - crit\nnon_goals:\n    - ng\n";

    #[test]
    fn valid_document_passes() {
        validate_purpose(VALID).unwrap();
    }

    #[test]
    fn missing_required_field_fails() {
        let missing_audience = VALID.replace("audience: aud\n", "");

        let error = validate_purpose(&missing_audience).unwrap_err();

        assert!(error.to_string().contains("audience"));
    }

    #[test]
    fn empty_content_fails() {
        assert!(validate_purpose("").is_err());
    }

    #[test]
    fn open_questions_is_optional() {
        // VALIDにはopen_questionsがない
        validate_purpose(VALID).unwrap();

        let with_questions = VALID.to_string() + "open_questions:\n  - q\n";
        validate_purpose(&with_questions).unwrap();
    }

    #[test]
    fn empty_open_questions_fails() {
        let empty_questions = VALID.to_string() + "open_questions: []\n";

        assert!(validate_purpose(&empty_questions).is_err());
    }

    #[test]
    fn unknown_top_level_field_fails() {
        let unknown = VALID.to_string() + "unknown_field: x\n";

        assert!(validate_purpose(&unknown).is_err());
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
    fn wrong_version_fails() {
        let wrong = VALID.replace("version: 1", "version: 2");

        assert!(validate_purpose(&wrong).is_err());
    }

    #[test]
    fn blank_string_fails() {
        let blank = VALID.replace("summary: sum", "summary: ' '");

        assert!(validate_purpose(&blank).is_err());
    }
}
