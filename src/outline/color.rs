use clap::ValueEnum;
use std::io::IsTerminal;
use std::ops::Range;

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
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum DelimiterPair {
    SquareBrackets,
    AngleBrackets,
}

impl DelimiterPair {
    fn open(self) -> u8 {
        match self {
            Self::SquareBrackets => b'[',
            Self::AngleBrackets => b'<',
        }
    }

    fn close(self) -> u8 {
        match self {
            Self::SquareBrackets => b']',
            Self::AngleBrackets => b'>',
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

pub(super) fn colorize_punctuation(symbol: &str) -> String {
    AnsiStyle::Dim.apply(symbol)
}

pub(super) fn colorize_signature(signature: &str) -> String {
    let bytes = signature.as_bytes();
    let mut output = String::with_capacity(signature.len() + 32);
    let mut index = 0;

    while index < bytes.len() {
        let byte = bytes[index];

        if matches!(byte, b'"' | b'\'' | b'`') {
            let end = quoted_literal_end(bytes, index, byte);
            push_colored(&mut output, AnsiStyle::Green, &signature[index..end]);
            index = end;
            continue;
        }

        if byte == b'@' && index + 1 < bytes.len() && is_identifier_start(bytes[index + 1]) {
            let end = annotation_end(bytes, index + 1);
            push_colored(&mut output, AnsiStyle::Cyan, &signature[index..end]);
            index = end;
            continue;
        }

        if byte == b'#' && index + 1 < bytes.len() && bytes[index + 1] == b'[' {
            let end = balanced_delimiters_end(bytes, index + 1, DelimiterPair::SquareBrackets);
            push_colored(&mut output, AnsiStyle::Cyan, &signature[index..end]);
            index = end;
            continue;
        }

        if is_identifier_start(byte) {
            let end = identifier_end(bytes, index);
            let word = &signature[index..end];
            if let Some(style) = classify_identifier(signature, index..end) {
                push_colored(&mut output, style, word);
            } else {
                output.push_str(word);
            }
            index = end;
            continue;
        }

        if let Some(symbol_len) = leading_punctuation_len(&signature[index..]) {
            push_colored(
                &mut output,
                AnsiStyle::Dim,
                &signature[index..index + symbol_len],
            );
            index += symbol_len;
            continue;
        }

        let ch = signature[index..].chars().next().unwrap();
        output.push(ch);
        index += ch.len_utf8();
    }

    output
}

fn push_colored(output: &mut String, style: AnsiStyle, text: &str) {
    output.push_str(style.code());
    output.push_str(text);
    output.push_str(RESET);
}

fn is_identifier_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

fn is_identifier_continue(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn identifier_end(bytes: &[u8], start: usize) -> usize {
    let mut index = start + 1;
    while index < bytes.len() && is_identifier_continue(bytes[index]) {
        index += 1;
    }
    index
}

fn quoted_literal_end(bytes: &[u8], start: usize, quote: u8) -> usize {
    let mut index = start + 1;
    while index < bytes.len() {
        if bytes[index] == b'\\' && quote != b'`' && index + 1 < bytes.len() {
            index += 2;
            continue;
        }
        if bytes[index] == quote {
            return index + 1;
        }
        index += 1;
    }
    bytes.len()
}

fn annotation_end(bytes: &[u8], start: usize) -> usize {
    let mut index = identifier_end(bytes, start);
    while index + 1 < bytes.len() && bytes[index] == b'.' && is_identifier_start(bytes[index + 1]) {
        index = identifier_end(bytes, index + 1);
    }
    index
}

fn balanced_delimiters_end(bytes: &[u8], start: usize, pair: DelimiterPair) -> usize {
    let mut depth = 0usize;
    let mut index = start;
    while index < bytes.len() {
        if bytes[index] == pair.open() {
            depth += 1;
        } else if bytes[index] == pair.close() {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return index + 1;
            }
        }
        index += 1;
    }
    bytes.len()
}

fn leading_punctuation_len(rest: &str) -> Option<usize> {
    if rest.starts_with("->") || rest.starts_with("=>") || rest.starts_with("::") {
        return Some(2);
    }
    match rest.as_bytes().first().copied() {
        Some(
            b'{' | b'}' | b'(' | b')' | b'[' | b']' | b'<' | b'>' | b':' | b',' | b';' | b'='
            | b'&' | b'*' | b'?' | b'|' | b'~',
        ) => Some(1),
        _ => None,
    }
}

fn classify_identifier(signature: &str, range: Range<usize>) -> Option<AnsiStyle> {
    let word = &signature[range.start..range.end];
    let rest = &signature[range.end..];

    if is_strict_keyword(word) {
        return Some(AnsiStyle::Magenta);
    }
    if is_followed_by_parameter_list(rest) {
        return Some(AnsiStyle::BoldBlue);
    }
    if is_contextual_keyword(word) && !is_followed_by_colon(rest) {
        return Some(AnsiStyle::Magenta);
    }
    if is_primitive_type(word) || is_pascal_case(word) {
        return Some(AnsiStyle::Yellow);
    }
    None
}

fn is_followed_by_colon(rest: &str) -> bool {
    let trimmed = rest.trim_start();
    trimmed.starts_with(':') && !trimmed.starts_with("::")
}

fn is_followed_by_parameter_list(rest: &str) -> bool {
    let trimmed = rest.trim_start();
    if trimmed.starts_with('(') {
        return true;
    }
    let bytes = trimmed.as_bytes();
    let after_generics = match bytes.first().copied() {
        Some(b'<') => &trimmed[balanced_delimiters_end(bytes, 0, DelimiterPair::AngleBrackets)..],
        Some(b'[') => &trimmed[balanced_delimiters_end(bytes, 0, DelimiterPair::SquareBrackets)..],
        _ => return false,
    };
    after_generics.trim_start().starts_with('(')
}

fn is_strict_keyword(word: &str) -> bool {
    matches!(
        word,
        "pub"
            | "fn"
            | "struct"
            | "enum"
            | "trait"
            | "impl"
            | "mod"
            | "const"
            | "static"
            | "type"
            | "crate"
            | "super"
            | "where"
            | "export"
            | "interface"
            | "class"
            | "function"
            | "let"
            | "var"
            | "namespace"
            | "module"
            | "func"
            | "def"
            | "val"
            | "object"
            | "companion"
            | "typealias"
            | "constructor"
            | "protocol"
            | "actor"
            | "extension"
            | "init"
            | "subscript"
            | "associatedtype"
            | "case"
            | "macro"
            | "private"
            | "fileprivate"
            | "public"
            | "protected"
            | "internal"
            | "async"
            | "throws"
            | "suspend"
    )
}

fn is_contextual_keyword(word: &str) -> bool {
    matches!(
        word,
        "abstract"
            | "readonly"
            | "default"
            | "data"
            | "value"
            | "sealed"
            | "open"
            | "final"
            | "override"
            | "mutating"
            | "get"
            | "set"
    )
}

fn is_primitive_type(word: &str) -> bool {
    matches!(
        word,
        "bool"
            | "char"
            | "str"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "u128"
            | "usize"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "i128"
            | "isize"
            | "f32"
            | "f64"
            | "string"
            | "number"
            | "boolean"
            | "void"
            | "never"
            | "unknown"
            | "any"
            | "int"
            | "int8"
            | "int16"
            | "int32"
            | "int64"
            | "uint"
            | "uint8"
            | "uint16"
            | "uint32"
            | "uint64"
            | "float32"
            | "float64"
            | "byte"
            | "rune"
            | "error"
            | "bytes"
            | "float"
            | "list"
            | "dict"
            | "tuple"
            | "None"
    )
}

fn is_pascal_case(word: &str) -> bool {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_uppercase() {
        return false;
    }
    let has_lowercase = word.chars().any(|ch| ch.is_ascii_lowercase());
    word.len() == 1 || has_lowercase
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colorizes_keywords_functions_types_and_annotations() {
        let colored = colorize_signature("pub fn collect<T>(value: &Path) -> Result<T>");

        assert!(colored.contains(&AnsiStyle::Magenta.apply("pub")));
        assert!(colored.contains(&AnsiStyle::Magenta.apply("fn")));
        assert!(colored.contains(&AnsiStyle::BoldBlue.apply("collect")));
        assert!(colored.contains("value"));
        assert!(!colored.contains(&AnsiStyle::Magenta.apply("value")));
        assert!(colored.contains(&AnsiStyle::Yellow.apply("Path")));
        assert!(colored.contains(&AnsiStyle::Yellow.apply("Result")));
        assert!(colored.contains(&AnsiStyle::Dim.apply("->")));
    }

    #[test]
    fn colorizes_decorators_and_quoted_literals() {
        let colored = colorize_signature("@dataclass class User");
        assert!(colored.contains(&AnsiStyle::Cyan.apply("@dataclass")));
        assert!(colored.contains(&AnsiStyle::Magenta.apply("class")));
        assert!(colored.contains(&AnsiStyle::Yellow.apply("User")));

        let tagged = colorize_signature("ID string `json:\"id\"`");
        assert!(tagged.contains(&AnsiStyle::Green.apply("`json:\"id\"`")));
        assert!(tagged.contains(&AnsiStyle::Yellow.apply("string")));
    }

    #[test]
    fn colorizes_generic_go_and_python_functions() {
        let go_fn = colorize_signature("func Map[T any](items []T) []T");
        assert!(go_fn.contains(&AnsiStyle::Magenta.apply("func")));
        assert!(go_fn.contains(&AnsiStyle::BoldBlue.apply("Map")));
        assert!(go_fn.contains(&AnsiStyle::Yellow.apply("T")));
        assert!(go_fn.contains(&AnsiStyle::Yellow.apply("any")));

        let py_fn = colorize_signature("def first[T](items: list[T]) -> T");
        assert!(py_fn.contains(&AnsiStyle::Magenta.apply("def")));
        assert!(py_fn.contains(&AnsiStyle::BoldBlue.apply("first")));
        assert!(py_fn.contains(&AnsiStyle::Yellow.apply("list")));
    }
}
