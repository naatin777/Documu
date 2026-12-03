use crate::id::{GoalId, RequirementId};
use std::path::PathBuf;

#[derive(thiserror::Error, Debug)]
pub enum Diagnostic {
    // document file structure
    #[error("{}: not found", path.display())]
    DocumentNotFound { path: PathBuf },
    #[error("{}: is empty", path.display())]
    DocumentEmpty { path: PathBuf },
    #[error("{}: {message}", path.display())]
    DocumentUnreadable { path: PathBuf, message: String },
    #[error("{}: is invalid\n{message}", path.display())]
    InvalidYaml { path: PathBuf, message: String },
    #[error("{}: is invalid\n{}", path.display(), errors.join("\n"))]
    SchemaMismatch { path: PathBuf, errors: Vec<String> },
    #[error("{}: {message}", path.display())]
    InvalidStructure { path: PathBuf, message: String },
    // glossary
    #[error("{}: duplicate term name at {location}: {term} (first defined at {first_location})", path.display())]
    DuplicateTermName {
        path: PathBuf,
        term: String,
        location: String,
        first_location: String,
    },
    #[error("{}: duplicate avoid term at {location}: {term} (first defined at {first_location})", path.display())]
    DuplicateAvoidTerm {
        path: PathBuf,
        term: String,
        location: String,
        first_location: String,
    },
    // goals
    #[error("{}: goal filename must be lowercase letters, digits, and hyphens, such as prevent-scope-creep.yml", path.display())]
    InvalidGoalFilename { path: PathBuf },
    #[error("{goal}: duplicate refines target: {target}")]
    DuplicateRefinesTarget { goal: GoalId, target: String },
    #[error("{goal}: refines unknown goal: {target}")]
    RefinesUnknownGoal { goal: GoalId, target: String },
    #[error("{goal}: refinement cycle detected through {through}")]
    RefinementCycle { goal: GoalId, through: GoalId },
    #[error(
        "{goal}: intermediate goal must not have responsibility because it is refined by other goals"
    )]
    IntermediateGoalWithResponsibility { goal: GoalId },
    #[error("{goal}: terminal goal must have responsibility because no other goal refines it")]
    TerminalGoalWithoutResponsibility { goal: GoalId },
    // requirements
    #[error("{}: requirement filename must be lowercase letters, digits, and hyphens, such as unknown-goal-reference-is-error.yml", path.display())]
    InvalidRequirementFilename { path: PathBuf },
    #[error("{requirement}: duplicate realizes target: {target}")]
    DuplicateRealizesTarget {
        requirement: RequirementId,
        target: String,
    },
    #[error("{requirement}: realizes unknown goal: {target}")]
    RealizesUnknownGoal {
        requirement: RequirementId,
        target: String,
    },
    #[error(
        "{requirement}: realizes intermediate goal: {target} because it is already realized through its subgoals"
    )]
    RealizesIntermediateGoal {
        requirement: RequirementId,
        target: String,
    },
    #[error("{requirement}: realizes goal responsible to {responsibility}, not software: {target}")]
    RealizesNonSoftwareGoal {
        requirement: RequirementId,
        target: String,
        responsibility: String,
    },
    // verification tests
    #[error("{requirement}: requirement has no verification test")]
    MissingVerificationTest { requirement: RequirementId },
    #[error("{requirement}: verification test file not found: {file}")]
    VerificationTestFileNotFound {
        requirement: RequirementId,
        file: String,
    },
    #[error("{requirement}: verification test not found in {file}: {test}")]
    VerificationTestNotFound {
        requirement: RequirementId,
        file: String,
        test: String,
    },
    #[error("{requirement}: not a test in {file}: {test}")]
    VerificationTestNotATest {
        requirement: RequirementId,
        file: String,
        test: String,
    },
    #[error("{requirement}: duplicate verification test in {file}: {test}")]
    DuplicateVerificationTest {
        requirement: RequirementId,
        file: String,
        test: String,
    },
    #[error("{}:{line}: test is not listed in any requirement: {test}", path.display())]
    UnlistedTest {
        path: PathBuf,
        line: usize,
        test: String,
    },
    // verify scan configuration
    #[error("verify: unsupported language: {language}")]
    UnsupportedVerifyLanguage { language: String },
    #[error("verify: {language}: dir does not exist: {dir}")]
    VerifyDirNotFound { language: String, dir: String },
}
