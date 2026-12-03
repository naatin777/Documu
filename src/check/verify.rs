use super::invalid_data_errors;
use crate::error::Result;
use crate::id::RequirementId;
use crate::verify_scan::VerifyReference;
use std::collections::BTreeSet;

pub(crate) fn validate_references(
    requirement_ids: &BTreeSet<RequirementId>,
    references: &[VerifyReference],
) -> Result<()> {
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
