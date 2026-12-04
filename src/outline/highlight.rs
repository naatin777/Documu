use super::signature::{Signature, SignatureSpan, SyntaxRole};
use super::{Declaration, SourceLanguage};
use std::collections::HashMap;
use std::sync::OnceLock;
use tree_sitter::{Language, Parser, Query, QueryCursor, StreamingIterator};

const TYPESCRIPT_EXTRA_QUERY: &str = r#"
[
  "function"
  "class"
  "const"
  "let"
  "var"
  "async"
  "await"
  "static"
  "extends"
] @keyword

(function_declaration name: (identifier) @function)
(generator_function_declaration name: (identifier) @function)
(method_definition name: (property_identifier) @function)
(method_signature name: (property_identifier) @function)
(call_expression function: (identifier) @function)
(decorator) @annotation

[
  (string)
  (template_string)
] @string

(number) @number
(regex) @string.regex
(comment) @comment

[
  (true)
  (false)
  (null)
  (undefined)
] @constant.builtin

(enum_assignment name: (property_identifier) @constant)

[
  "="
  "=>"
] @operator

[
  "("
  ")"
  "["
  "]"
  "{"
  "}"
] @punctuation.bracket

[
  ":"
  ","
  ";"
  "."
] @punctuation.delimiter
"#;

const GO_EXTRA_QUERY: &str = r#"
(method_elem name: (field_identifier) @function)

[
  "("
  ")"
  "["
  "]"
  "{"
  "}"
] @punctuation.bracket

[
  ":"
  ","
  ";"
  "."
] @punctuation.delimiter
"#;

const KOTLIN_EXTRA_QUERY: &str = r#"
[
  "("
  ")"
  "["
  "]"
  "{"
  "}"
] @punctuation.bracket

[
  ":"
  ","
  ";"
  "."
] @punctuation.delimiter
"#;

const PYTHON_EXTRA_QUERY: &str = r#"
(class_definition name: (identifier) @type)
(decorator) @annotation

[
  "("
  ")"
  "["
  "]"
  "{"
  "}"
] @punctuation.bracket

[
  ":"
  ","
  ";"
  "."
] @punctuation.delimiter

"->" @operator
"#;

const RUST_EXTRA_QUERY: &str = r#"
(enum_variant name: (identifier) @constant)
"->" @operator
"#;

const SWIFT_EXTRA_QUERY: &str = r#"
"->" @operator
"#;

pub(super) struct HighlightMap {
    byte_roles: Vec<Option<SyntaxRole>>,
}

impl HighlightMap {
    fn role_at(&self, byte_index: usize) -> Option<SyntaxRole> {
        self.byte_roles.get(byte_index).copied().flatten()
    }
}

pub(super) fn highlight_declarations(
    declarations: &mut [Declaration],
    source: &str,
    language: SourceLanguage,
) {
    let Some(highlights) = HighlightMap::from_source(source, language) else {
        return;
    };
    let source_tokens = SourceTokens::new(source);
    let mut token_cursor = 0;
    for declaration in declarations {
        highlight_declaration(declaration, &source_tokens, &highlights, &mut token_cursor);
    }
}

fn highlight_declaration(
    declaration: &mut Declaration,
    source_tokens: &SourceTokens<'_>,
    highlights: &HighlightMap,
    token_cursor: &mut usize,
) {
    if let Some(spans) = align_signature(
        &declaration.signature,
        source_tokens,
        highlights,
        token_cursor,
    ) {
        declaration.signature.spans = spans;
    }
    for member in &mut declaration.members {
        highlight_declaration(member, source_tokens, highlights, token_cursor);
    }
}

fn align_signature(
    signature: &Signature,
    source_tokens: &SourceTokens<'_>,
    highlights: &HighlightMap,
    token_cursor: &mut usize,
) -> Option<Vec<SignatureSpan>> {
    let signature_tokens = lex_tokens(signature.text());
    if signature_tokens.is_empty() {
        return None;
    }
    let source_indices = find_token_subsequence(
        source_tokens,
        signature.text(),
        &signature_tokens,
        *token_cursor,
    )?;
    *token_cursor = source_indices.last().copied().unwrap_or(*token_cursor) + 1;

    let mut spans = Vec::new();
    for (signature_token, source_index) in signature_tokens.iter().zip(source_indices.iter()) {
        let source_token = source_tokens.tokens[*source_index];
        let Some(role) = highlights.role_at(source_token.start) else {
            continue;
        };
        push_span(&mut spans, signature_token.start, signature_token.end, role);
    }
    Some(spans)
}

fn push_span(spans: &mut Vec<SignatureSpan>, start: usize, end: usize, role: SyntaxRole) {
    if let Some(last) = spans.last_mut()
        && last.role == role
        && last.range.end == start
    {
        last.range.end = end;
        return;
    }
    spans.push(SignatureSpan {
        range: start..end,
        role,
    });
}

type TokenIndices = Vec<usize>;

fn find_token_subsequence(
    source_tokens: &SourceTokens<'_>,
    signature: &str,
    signature_tokens: &[LexToken],
    token_cursor: usize,
) -> Option<TokenIndices> {
    let first = token_text(signature, signature_tokens[0]);
    let starts = source_tokens.positions.get(first)?;
    let mut best: Option<(usize, usize, Vec<usize>)> = None;
    for &start in starts.iter().filter(|start| **start >= token_cursor) {
        let mut indices = vec![start];
        let mut current = start;
        let mut matched = true;
        for signature_token in &signature_tokens[1..] {
            let wanted = token_text(signature, *signature_token);
            let Some(positions) = source_tokens.positions.get(wanted) else {
                matched = false;
                break;
            };
            let next = positions.partition_point(|position| *position <= current);
            let Some(position) = positions.get(next) else {
                matched = false;
                break;
            };
            indices.push(*position);
            current = *position;
        }
        if !matched {
            continue;
        }
        let end = indices.last().copied().unwrap_or(start) + 1;
        let skipped = end - start - signature_tokens.len();
        best = match best {
            Some((best_skipped, best_end, _))
                if best_skipped < skipped || (best_skipped == skipped && best_end <= end) =>
            {
                best
            }
            _ => Some((skipped, end, indices)),
        };
        if best.as_ref().is_some_and(|(skipped, _, _)| *skipped == 0) {
            break;
        }
    }
    best.map(|(_, _, indices)| indices)
}

fn token_text(text: &str, token: LexToken) -> &str {
    &text[token.start..token.end]
}

struct SourceTokens<'a> {
    tokens: Vec<LexToken>,
    positions: HashMap<&'a str, TokenIndices>,
}

impl<'a> SourceTokens<'a> {
    fn new(source: &'a str) -> Self {
        let tokens = lex_tokens(source);
        let mut positions = HashMap::new();
        for (index, token) in tokens.iter().enumerate() {
            positions
                .entry(token_text(source, *token))
                .or_insert_with(Vec::new)
                .push(index);
        }
        Self { tokens, positions }
    }
}

#[derive(Clone, Copy, Debug)]
struct LexToken {
    start: usize,
    end: usize,
}

fn lex_tokens(text: &str) -> Vec<LexToken> {
    let mut tokens = Vec::new();
    let mut iter = text.char_indices().peekable();
    while let Some((start, ch)) = iter.next() {
        if ch.is_whitespace() {
            continue;
        }
        if matches!(ch, '"' | '`') {
            let mut end = text.len();
            while let Some((index, next)) = iter.next() {
                if next == '\\' && ch != '`' {
                    iter.next();
                    continue;
                }
                if next == ch {
                    end = index + next.len_utf8();
                    break;
                }
            }
            tokens.push(LexToken { start, end });
            continue;
        }
        if is_word_char(ch) {
            let mut end = start + ch.len_utf8();
            while let Some(&(index, next)) = iter.peek() {
                if !is_word_char(next) {
                    break;
                }
                iter.next();
                end = index + next.len_utf8();
            }
            tokens.push(LexToken { start, end });
            continue;
        }

        tokens.push(LexToken {
            start,
            end: start + ch.len_utf8(),
        });
    }
    tokens
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

impl HighlightMap {
    fn from_source(source: &str, language: SourceLanguage) -> Option<Self> {
        let tree_sitter_language = tree_sitter_language(language);
        let mut parser = Parser::new();
        parser.set_language(&tree_sitter_language).ok()?;
        let tree = parser.parse(source, None)?;
        let query = highlight_query(language);
        let mut cursor = QueryCursor::new();
        let mut matches = cursor.captures(query, tree.root_node(), source.as_bytes());
        let mut byte_highlights = vec![None; source.len()];
        while let Some((query_match, capture_index)) = matches.next() {
            let capture = query_match.captures()[*capture_index];
            let capture_name = query.capture_names()[capture.index as usize];
            let Some(highlight) = capture_highlight(capture_name) else {
                continue;
            };
            for byte_highlight in byte_highlights
                .iter_mut()
                .take(capture.node.end_byte())
                .skip(capture.node.start_byte())
            {
                let replaces_existing = byte_highlight.is_none_or(|existing: CaptureHighlight| {
                    highlight.priority >= existing.priority
                });
                if replaces_existing {
                    *byte_highlight = Some(highlight);
                }
            }
        }
        let byte_roles = byte_highlights
            .into_iter()
            .map(|highlight| highlight.map(|highlight| highlight.role))
            .collect();
        Some(Self { byte_roles })
    }
}

#[derive(Clone, Copy)]
struct CaptureHighlight {
    role: SyntaxRole,
    priority: u8,
}

impl CaptureHighlight {
    fn new(role: SyntaxRole, priority: u8) -> Self {
        Self { role, priority }
    }
}

fn capture_highlight(capture_name: &str) -> Option<CaptureHighlight> {
    if matches!(capture_name, "attribute" | "annotation") {
        return Some(CaptureHighlight::new(SyntaxRole::Annotation, 80));
    }
    if capture_name.starts_with("keyword")
        || matches!(
            capture_name,
            "conditional" | "exception" | "include" | "repeat"
        )
    {
        return Some(CaptureHighlight::new(SyntaxRole::Keyword, 70));
    }
    if capture_name.starts_with("function") {
        return Some(CaptureHighlight::new(SyntaxRole::Function, 60));
    }
    if capture_name.starts_with("type") || capture_name == "namespace" {
        return Some(CaptureHighlight::new(SyntaxRole::Type, 50));
    }
    if capture_name.starts_with("constant") && !capture_name.starts_with("constant.builtin") {
        return Some(CaptureHighlight::new(SyntaxRole::Constant, 45));
    }
    if capture_name.starts_with("string")
        || capture_name.starts_with("character")
        || capture_name.starts_with("number")
        || matches!(
            capture_name,
            "boolean" | "constant.builtin" | "escape" | "float" | "none"
        )
    {
        return Some(CaptureHighlight::new(SyntaxRole::Literal, 40));
    }
    if capture_name.starts_with("punctuation") || capture_name == "operator" {
        return Some(CaptureHighlight::new(SyntaxRole::Punctuation, 30));
    }
    if capture_name.starts_with("comment") {
        return Some(CaptureHighlight::new(SyntaxRole::Punctuation, 20));
    }
    None
}

fn tree_sitter_language(language: SourceLanguage) -> Language {
    match language {
        SourceLanguage::Go => tree_sitter_go::LANGUAGE.into(),
        SourceLanguage::Kotlin => tree_sitter_kotlin_sg::LANGUAGE.into(),
        SourceLanguage::Python => tree_sitter_python::LANGUAGE.into(),
        SourceLanguage::Rust => tree_sitter_rust::LANGUAGE.into(),
        SourceLanguage::Swift => tree_sitter_swift::LANGUAGE.into(),
        SourceLanguage::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        SourceLanguage::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
    }
}

fn highlight_query(language: SourceLanguage) -> &'static Query {
    static GO: OnceLock<Query> = OnceLock::new();
    static KOTLIN: OnceLock<Query> = OnceLock::new();
    static PYTHON: OnceLock<Query> = OnceLock::new();
    static RUST: OnceLock<Query> = OnceLock::new();
    static SWIFT: OnceLock<Query> = OnceLock::new();
    static TYPESCRIPT: OnceLock<Query> = OnceLock::new();
    static TSX: OnceLock<Query> = OnceLock::new();

    match language {
        SourceLanguage::Go => GO.get_or_init(|| compile_highlight_query(language)),
        SourceLanguage::Kotlin => KOTLIN.get_or_init(|| compile_highlight_query(language)),
        SourceLanguage::Python => PYTHON.get_or_init(|| compile_highlight_query(language)),
        SourceLanguage::Rust => RUST.get_or_init(|| compile_highlight_query(language)),
        SourceLanguage::Swift => SWIFT.get_or_init(|| compile_highlight_query(language)),
        SourceLanguage::TypeScript => TYPESCRIPT.get_or_init(|| compile_highlight_query(language)),
        SourceLanguage::Tsx => TSX.get_or_init(|| compile_highlight_query(language)),
    }
}

fn compile_highlight_query(language: SourceLanguage) -> Query {
    let source = format!(
        "{}{}",
        base_highlight_query(language),
        extra_highlight_query(language)
    );
    Query::new(&tree_sitter_language(language), &source)
        .expect("bundled tree-sitter highlight query must compile")
}

fn base_highlight_query(language: SourceLanguage) -> &'static str {
    match language {
        SourceLanguage::Go => tree_sitter_go::HIGHLIGHTS_QUERY,
        SourceLanguage::Kotlin => tree_sitter_kotlin_sg::HIGHLIGHTS_QUERY,
        SourceLanguage::Python => tree_sitter_python::HIGHLIGHTS_QUERY,
        SourceLanguage::Rust => tree_sitter_rust::HIGHLIGHTS_QUERY,
        SourceLanguage::Swift => tree_sitter_swift::HIGHLIGHTS_QUERY,
        SourceLanguage::TypeScript | SourceLanguage::Tsx => {
            tree_sitter_typescript::HIGHLIGHTS_QUERY
        }
    }
}

fn extra_highlight_query(language: SourceLanguage) -> &'static str {
    match language {
        SourceLanguage::Go => GO_EXTRA_QUERY,
        SourceLanguage::Python => PYTHON_EXTRA_QUERY,
        SourceLanguage::Rust => RUST_EXTRA_QUERY,
        SourceLanguage::Swift => SWIFT_EXTRA_QUERY,
        SourceLanguage::TypeScript | SourceLanguage::Tsx => TYPESCRIPT_EXTRA_QUERY,
        SourceLanguage::Kotlin => KOTLIN_EXTRA_QUERY,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outline::{OutlineScope, rust};

    #[test]
    fn highlight_queries_compile_for_all_languages() {
        for language in [
            SourceLanguage::Go,
            SourceLanguage::Kotlin,
            SourceLanguage::Python,
            SourceLanguage::Rust,
            SourceLanguage::Swift,
            SourceLanguage::TypeScript,
            SourceLanguage::Tsx,
        ] {
            highlight_query(language);
        }
    }

    #[test]
    fn aligns_multilanguage_signatures_to_full_source() {
        let cases: [(SourceLanguage, &str, &[&str]); 6] = [
            (
                SourceLanguage::Go,
                "package sample\n\ntype User struct {\n    ID string `json:\"id\"`\n}\n\nfunc Greet(name string) string { return name }\n",
                &[
                    "type User struct",
                    "ID string `json:\"id\"`",
                    "func Greet(name string) string",
                ],
            ),
            (
                SourceLanguage::Kotlin,
                "data class User(val id: String)\nfun greet(name: String): String = name\n",
                &[
                    "data class User(val id: String)",
                    "fun greet(name: String): String",
                ],
            ),
            (
                SourceLanguage::Python,
                "class User:\n    id: str\n\n    @property\n    def display_name(self) -> str:\n        return self.id\n\ndef greet(name: str) -> str:\n    return name\n",
                &[
                    "class User",
                    "id: str",
                    "@property def display_name(self) -> str",
                    "def greet(name: str) -> str",
                ],
            ),
            (
                SourceLanguage::Swift,
                "public struct User {\n    public func greet(name: String) -> String { name }\n}\n",
                &[
                    "public struct User",
                    "public func greet(name: String) -> String",
                ],
            ),
            (
                SourceLanguage::TypeScript,
                "export interface User {\n  id: string\n}\nexport function greet(name: string): string {\n  return name\n}\n",
                &[
                    "export interface User",
                    "id: string",
                    "export function greet(name: string): string",
                ],
            ),
            (
                SourceLanguage::Tsx,
                "export interface ButtonProps {\n  label: string\n}\nexport const Button = ({ label }: ButtonProps): JSX.Element => {\n  return <button>{label}</button>\n}\n",
                &[
                    "export interface ButtonProps",
                    "label: string",
                    "export const Button = ({ label }: ButtonProps): JSX.Element",
                ],
            ),
        ];

        for (language, source, expected) in cases {
            let mut declarations = language.extract(source, OutlineScope::Public);
            highlight_declarations(&mut declarations, source, language);
            let mut flattened = Vec::new();
            flatten_declarations(&declarations, &mut flattened);
            for expected in expected {
                let declaration = flattened
                    .iter()
                    .find(|declaration| declaration.signature.text() == *expected)
                    .unwrap_or_else(|| panic!("missing declaration {expected}"));
                assert!(
                    !declaration.signature.spans().is_empty(),
                    "missing highlight spans for {expected}"
                );
            }
        }
    }

    fn flatten_declarations<'a>(
        declarations: &'a [Declaration],
        output: &mut Vec<&'a Declaration>,
    ) {
        for declaration in declarations {
            output.push(declaration);
            flatten_declarations(&declaration.members, output);
        }
    }

    #[test]
    fn enum_members_and_literals_keep_distinct_roles() {
        let source = r#"
export enum Role {
    Admin = "admin",
}
"#;
        let mut declarations = SourceLanguage::TypeScript.extract(source, OutlineScope::Public);
        highlight_declarations(&mut declarations, source, SourceLanguage::TypeScript);
        let member = &declarations[0].members[0];
        assert!(has_span(member, "Admin", SyntaxRole::Constant));
        assert!(has_span(member, "\"admin\"", SyntaxRole::Literal));
    }

    fn has_span(declaration: &Declaration, text: &str, role: SyntaxRole) -> bool {
        declaration.signature.spans().iter().any(|span| {
            span.role == role && &declaration.signature.text()[span.range.clone()] == text
        })
    }

    #[test]
    fn aligns_slice_parameters_and_multiline_trailing_commas() {
        let source = r#"
pub(super) fn collect_source_files(
    project_dir: &Path,
    paths: &[PathBuf],
) -> Result<Vec<SourceFile>> {
    Ok(files)
}
"#;
        let mut declarations = rust::extract(source, OutlineScope::Public);
        highlight_declarations(&mut declarations, source, SourceLanguage::Rust);
        assert!(!declarations[0].signature.spans().is_empty());
    }

    #[test]
    fn aligns_rust_signatures_to_full_source() {
        let source = r#"
pub(crate) fn yaml_files(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    Ok(paths)
}

pub(crate) fn validate_file(
    path: &Path,
    document: &DocumentType,
) -> Result<Value, Vec<Diagnostic>> {
    validate_content()
}
"#;
        let mut declarations = rust::extract(source, OutlineScope::Public);
        highlight_declarations(&mut declarations, source, SourceLanguage::Rust);
        for declaration in &declarations {
            eprintln!(
                "{} => {:?}",
                declaration.signature.text(),
                declaration.signature.spans()
            );
        }
        assert!(
            declarations
                .iter()
                .all(|declaration| !declaration.signature.spans().is_empty())
        );
    }
}
