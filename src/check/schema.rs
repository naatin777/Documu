use crate::diagnostic::Diagnostic;
use crate::docs::{DocumentType, SemanticValidator};
use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub(crate) fn yaml_files(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut paths = fs::read_dir(dir)?
        .collect::<std::io::Result<Vec<_>>>()?
        .into_iter()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "yml"))
        .collect::<Vec<_>>();
    paths.sort();
    Ok(paths)
}

pub(crate) fn validate_file(
    path: &Path,
    document: &DocumentType,
) -> Result<Value, Vec<Diagnostic>> {
    let content = fs::read_to_string(path).map_err(|error| {
        vec![if error.kind() == io::ErrorKind::NotFound {
            Diagnostic::DocumentNotFound {
                path: path.to_path_buf(),
            }
        } else {
            Diagnostic::DocumentUnreadable {
                path: path.to_path_buf(),
                message: error.to_string(),
            }
        }]
    })?;
    if content.trim().is_empty() {
        return Err(vec![Diagnostic::DocumentEmpty {
            path: path.to_path_buf(),
        }]);
    }
    validate_document(
        &content,
        document.schema_yaml,
        document.semantic_validator,
        path,
    )
}

pub(crate) fn validate_document(
    content: &str,
    schema_yaml: &str,
    semantic_validator: Option<SemanticValidator>,
    path: &Path,
) -> Result<Value, Vec<Diagnostic>> {
    let instance =
        validate_schema(content, schema_yaml, path).map_err(|diagnostic| vec![diagnostic])?;
    if let Some(validator) = semantic_validator {
        let diagnostics = validator(&instance, path);
        if !diagnostics.is_empty() {
            return Err(diagnostics);
        }
    }
    Ok(instance)
}

pub(crate) fn validate_schema(
    content: &str,
    schema_yaml: &str,
    path: &Path,
) -> Result<Value, Diagnostic> {
    let instance: Value = parse_yaml(content).map_err(|message| Diagnostic::InvalidYaml {
        path: path.to_path_buf(),
        message,
    })?;
    let schema: Value = parse_yaml(schema_yaml).expect("embedded schema must be valid YAML");
    let validator = jsonschema::validator_for(&schema).expect("embedded schema must compile");

    let errors = validator
        .iter_errors(&instance)
        .map(|error| {
            let instance_path = error.instance_path();
            if instance_path.is_empty() {
                error.to_string()
            } else {
                format!("{instance_path}: {error}")
            }
        })
        .collect::<Vec<_>>();
    if errors.is_empty() {
        Ok(instance)
    } else {
        Err(Diagnostic::SchemaMismatch {
            path: path.to_path_buf(),
            errors,
        })
    }
}

pub(crate) fn parse_yaml(content: &str) -> Result<Value, String> {
    serde_saphyr::from_str_with_options(
        content,
        serde_saphyr::options! {
            strict_booleans: true,
            underscored_numbers_as_strings: true,
        },
    )
    .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::glossary::validate_uniqueness;
    use crate::docs::{ADR_SCHEMA_YAML, GLOSSARY_SCHEMA_YAML, PURPOSE_SCHEMA_YAML};
    use std::fs;

    const VALID_PURPOSE: &str = "version: 1\nsummary: sum\naudience: aud\nproblem:\n  failures:\n    - fail\n  root_cause: cause\n  existing_limits:\n    - approach: app\n      limitation: lim\ntarget:\n  change: ch\n  criteria:\n    - crit\nnon_goals:\n    - ng\n";

    const VALID_GLOSSARY: &str = "version: 1\nterms:\n  - term: Documu\n    definition: CLI tool\n";

    const VALID_ADR: &str = "version: 1\ntitle: YAML over Markdown\ncontext: need structure\ndecision: use YAML\nconsequences:\n  positive:\n    - validatable\n  negative:\n    - verbose\nalternatives:\n  - alternative: Markdown\n    reason: no schema\n";

    fn validate_purpose(content: &str) -> Result<(), String> {
        validate_document(content, PURPOSE_SCHEMA_YAML, None, Path::new("test.yml"))
            .map(|_| ())
            .map_err(|diagnostics| join_diagnostics(&diagnostics))
    }

    fn validate_glossary(content: &str) -> Result<(), String> {
        validate_document(
            content,
            GLOSSARY_SCHEMA_YAML,
            Some(validate_uniqueness),
            Path::new("test.yml"),
        )
        .map(|_| ())
        .map_err(|diagnostics| join_diagnostics(&diagnostics))
    }

    fn validate_adr(content: &str) -> Result<(), String> {
        validate_document(content, ADR_SCHEMA_YAML, None, Path::new("test.yml"))
            .map(|_| ())
            .map_err(|diagnostics| join_diagnostics(&diagnostics))
    }

    fn join_diagnostics(diagnostics: &[Diagnostic]) -> String {
        diagnostics
            .iter()
            .map(|diagnostic| diagnostic.to_string())
            .collect::<Vec<_>>()
            .join("\n")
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
        assert!(error.contains("\"audience\" is a required property"));
        assert!(!error.contains("/: \"audience\""));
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
    fn valid_glossary_passes() {
        validate_glossary(VALID_GLOSSARY).unwrap();
    }

    #[test]
    fn glossary_with_avoid_terms_passes() {
        let with_avoid_terms = "version: 1\nterms:\n  - term: check\n    definition: command\n    avoid_terms:\n      - term: validate\n        reason: too narrow\n";

        validate_glossary(with_avoid_terms).unwrap();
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
