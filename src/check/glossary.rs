use jsonschema::paths::Location;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io;

pub(crate) fn validate_uniqueness(instance: &Value) -> io::Result<()> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::schema::validate_content;
    use crate::docs::GLOSSARY_SCHEMA_YAML;
    use std::io;

    fn validate_glossary(content: &str) -> io::Result<()> {
        validate_content(content, GLOSSARY_SCHEMA_YAML, Some(validate_uniqueness)).map(|_| ())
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
}
