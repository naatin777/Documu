use crate::diagnostic::Diagnostic;
use jsonschema::paths::Location;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

pub(crate) fn validate_uniqueness(instance: &Value, path: &Path) -> Vec<Diagnostic> {
    let Some(terms) = instance.get("terms").and_then(Value::as_array) else {
        return Vec::new();
    };
    let terms_location = Location::new().join("terms");
    let mut diagnostics = duplicate_term_diagnostics(terms, &terms_location, false, path);
    for (index, entry) in terms.iter().enumerate() {
        if let Some(avoid_terms) = entry.get("avoid_terms").and_then(Value::as_array) {
            diagnostics.extend(duplicate_term_diagnostics(
                avoid_terms,
                &terms_location.join(index).join("avoid_terms"),
                true,
                path,
            ));
        }
    }
    diagnostics
}

fn duplicate_term_diagnostics(
    entries: &[Value],
    location: &Location,
    avoid_term: bool,
    path: &Path,
) -> Vec<Diagnostic> {
    let mut seen: BTreeMap<&str, Location> = BTreeMap::new();
    entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            let term = entry.get("term").and_then(Value::as_str)?;
            let term_location = location.join(index).join("term");
            if let Some(first_location) = seen.get(term) {
                let location = term_location.to_string();
                let first_location = first_location.to_string();
                Some(if avoid_term {
                    Diagnostic::DuplicateAvoidTerm {
                        path: path.to_path_buf(),
                        term: term.to_string(),
                        location,
                        first_location,
                    }
                } else {
                    Diagnostic::DuplicateTermName {
                        path: path.to_path_buf(),
                        term: term.to_string(),
                        location,
                        first_location,
                    }
                })
            } else {
                seen.insert(term, term_location);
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

    fn validate_glossary(content: &str) -> Result<(), String> {
        validate_content(
            content,
            GLOSSARY_SCHEMA_YAML,
            Some(validate_uniqueness),
            std::path::Path::new("test.yml"),
        )
        .map(|_| ())
        .map_err(|diagnostics| {
            diagnostics
                .iter()
                .map(|diagnostic| diagnostic.to_string())
                .collect::<Vec<_>>()
                .join("\n")
        })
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
