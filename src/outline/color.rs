use super::signature::{Signature, SyntaxRole};
use clap::ValueEnum;
use std::io::IsTerminal;

const RESET: &str = "\x1b[0m";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AnsiStyle {
    Dim,
    Green,
    Yellow,
    Magenta,
    Cyan,
    BoldBlue,
    BoldCyan,
}

impl AnsiStyle {
    fn code(self) -> &'static str {
        match self {
            Self::Dim => "\x1b[2m",
            Self::Green => "\x1b[32m",
            Self::Yellow => "\x1b[33m",
            Self::Magenta => "\x1b[35m",
            Self::Cyan => "\x1b[36m",
            Self::BoldBlue => "\x1b[1;34m",
            Self::BoldCyan => "\x1b[1;36m",
        }
    }

    fn apply(self, text: &str) -> String {
        format!("{}{text}{RESET}", self.code())
    }

    fn from_role(role: SyntaxRole) -> Self {
        match role {
            SyntaxRole::Keyword => Self::Magenta,
            SyntaxRole::Function => Self::BoldBlue,
            SyntaxRole::Type => Self::Yellow,
            SyntaxRole::Constant => Self::Yellow,
            SyntaxRole::Literal => Self::Green,
            SyntaxRole::Annotation => Self::Cyan,
            SyntaxRole::Punctuation => Self::Dim,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub enum ColorMode {
    Auto,
    Always,
    Never,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RenderStyle {
    Plain,
    Ansi,
}

impl ColorMode {
    pub fn resolve_for_stdout(self) -> RenderStyle {
        match self {
            Self::Always => RenderStyle::Ansi,
            Self::Never => RenderStyle::Plain,
            Self::Auto => {
                if std::io::stdout().is_terminal() && !is_no_color_set() {
                    RenderStyle::Ansi
                } else {
                    RenderStyle::Plain
                }
            }
        }
    }
}

fn is_no_color_set() -> bool {
    std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty())
}

pub(super) fn colorize_file_header(header: &str) -> String {
    AnsiStyle::BoldCyan.apply(header)
}

pub(super) fn colorize_punctuation(punctuation: &str) -> String {
    AnsiStyle::Dim.apply(punctuation)
}

pub(super) fn colorize_signature(signature: &Signature) -> String {
    if signature.spans().is_empty() {
        return signature.text().to_string();
    }

    let mut output = String::with_capacity(signature.text().len() + 64);
    let mut position = 0;
    for span in signature.spans() {
        output.push_str(&signature.text()[position..span.range.start]);
        output.push_str(AnsiStyle::from_role(span.role).code());
        output.push_str(&signature.text()[span.range.clone()]);
        output.push_str(RESET);
        position = span.range.end;
    }
    output.push_str(&signature.text()[position..]);
    output
}
