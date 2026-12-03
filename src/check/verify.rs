use crate::diagnostic::Diagnostic;
use crate::id::RequirementId;
use crate::verify_scan::VerifyReference;
use std::collections::BTreeSet;

pub(crate) fn validate_references(
    requirement_ids: &BTreeSet<RequirementId>,
    references: &[VerifyReference],
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for reference in references {
        if !requirement_ids.contains(&reference.requirement_id) {
            diagnostics.push(Diagnostic::UnknownVerifyReference {
                requirement: reference.requirement_id.clone(),
                path: reference.path.clone(),
                line: reference.line,
            });
        }
    }
    let referenced: BTreeSet<&str> = references
        .iter()
        .map(|reference| reference.requirement_id.as_str())
        .collect();
    for id in requirement_ids {
        if !referenced.contains(id.as_str()) {
            diagnostics.push(Diagnostic::MissingVerifyReference {
                requirement: id.clone(),
            });
        }
    }
    diagnostics
}
