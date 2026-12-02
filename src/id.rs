use std::fmt;

fn is_valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GoalId(String);

impl GoalId {
    pub fn parse(value: &str) -> Option<Self> {
        is_valid_id(value).then(|| Self(value.to_string()))
    }
}

impl fmt::Display for GoalId {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RequirementId(String);

impl RequirementId {
    pub fn parse(value: &str) -> Option<Self> {
        is_valid_id(value).then(|| Self(value.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RequirementId {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lowercase_hyphenated_id() {
        assert_eq!(
            GoalId::parse("prevent-scope-creep").unwrap().to_string(),
            "prevent-scope-creep"
        );
        assert_eq!(
            RequirementId::parse("unknown-goal-reference-is-error")
                .unwrap()
                .as_str(),
            "unknown-goal-reference-is-error"
        );
    }

    #[test]
    fn parses_id_with_digits() {
        assert!(GoalId::parse("goal-2").is_some());
    }

    #[test]
    fn rejects_empty_id() {
        assert!(GoalId::parse("").is_none());
        assert!(RequirementId::parse("").is_none());
    }

    #[test]
    fn rejects_uppercase_and_underscores() {
        assert!(GoalId::parse("Some-Goal").is_none());
        assert!(GoalId::parse("some_goal").is_none());
        assert!(RequirementId::parse("Invalid_Name").is_none());
    }

    #[test]
    fn rejects_empty_parts() {
        assert!(GoalId::parse("a--b").is_none());
        assert!(GoalId::parse("-a").is_none());
        assert!(GoalId::parse("a-").is_none());
    }
}
