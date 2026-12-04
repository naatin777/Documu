use std::ops::Range;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SyntaxRole {
    Keyword,
    Function,
    Type,
    Constant,
    Literal,
    Annotation,
    Punctuation,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct SignatureSpan {
    pub range: Range<usize>,
    pub role: SyntaxRole,
}

#[derive(Clone, Debug)]
pub struct Signature {
    text: String,
    pub(super) spans: Vec<SignatureSpan>,
}

impl Signature {
    pub(super) fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            spans: Vec::new(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub(super) fn spans(&self) -> &[SignatureSpan] {
        &self.spans
    }

    pub(super) fn with_suffix(&self, suffix: &str) -> Self {
        let mut signature = self.clone();
        signature.text.push_str(suffix);
        signature
    }
}

impl PartialEq for Signature {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl Eq for Signature {}

impl From<&str> for Signature {
    fn from(text: &str) -> Self {
        Self::plain(text)
    }
}

impl From<String> for Signature {
    fn from(text: String) -> Self {
        Self::plain(text)
    }
}
