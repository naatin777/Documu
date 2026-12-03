use crate::id::RequirementId;
use crate::verify_scan::VerifyReference;
use crate::violation::Violation;
use std::collections::BTreeSet;

pub(crate) fn validate_references(
    requirement_ids: &BTreeSet<RequirementId>,
    references: &[VerifyReference],
) -> Vec<Violation> {
    let mut violations = Vec::new();
    for reference in references {
        if !requirement_ids.contains(&reference.requirement_id) {
            violations.push(
                Violation::new(format!(
                    "verify reference targets unknown requirement: {}",
                    reference.requirement_id
                ))
                .with_path(reference.path.clone())
                .with_line(reference.line),
            );
        }
    }
    let referenced: BTreeSet<&str> = references
        .iter()
        .map(|reference| reference.requirement_id.as_str())
        .collect();
    for id in requirement_ids {
        if !referenced.contains(id.as_str()) {
            violations.push(Violation::new(format!(
                "{id}: requirement has no verify reference"
            )));
        }
    }
    violations
}
