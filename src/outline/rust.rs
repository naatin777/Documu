use super::OutlineScope;
use super::format::{format_block, normalize_declaration};
use ast_grep_core::Node;
use ast_grep_core::source::Doc;
use ast_grep_language::{LanguageExt, SupportLang};

#[derive(Clone, Copy, Eq, PartialEq)]
enum MemberVisibility {
    Explicit,
    Inherited,
}

pub(super) fn extract(source: &str, scope: OutlineScope) -> Vec<String> {
    let grep = SupportLang::Rust.ast_grep(source);
    extract_declarations_in(&grep.root(), source, scope, MemberVisibility::Explicit)
}

fn extract_declarations_in<D: Doc>(
    parent: &Node<D>,
    source: &str,
    scope: OutlineScope,
    visibility: MemberVisibility,
) -> Vec<String> {
    let mut declarations = Vec::new();
    for child in parent.children() {
        match child.kind().as_ref() {
            "function_item" => {
                if should_include(&child, scope, visibility) {
                    declarations.push(format_function(&child, source));
                }
            }
            "function_signature_item" => {
                if should_include(&child, scope, visibility) {
                    declarations.push(normalize_declaration(child.text().as_ref()));
                }
            }
            "struct_item" => {
                if should_include(&child, scope, visibility) {
                    declarations.push(format_struct(&child, source));
                }
            }
            "enum_item" => {
                if should_include(&child, scope, visibility) {
                    declarations.push(format_enum(&child, source));
                }
            }
            "type_item" => {
                if should_include(&child, scope, visibility) {
                    declarations.push(normalize_declaration(child.text().as_ref()));
                }
            }
            "associated_type" => {
                if visibility == MemberVisibility::Inherited {
                    declarations.push(normalize_declaration(child.text().as_ref()));
                }
            }
            "const_item" | "static_item" => {
                if should_include(&child, scope, visibility) {
                    declarations.push(format_const_or_static(&child, source));
                }
            }
            "trait_item" => {
                if should_include(&child, scope, MemberVisibility::Explicit) {
                    declarations.push(format_trait(&child, source, scope));
                }
            }
            "impl_item" => {
                if let Some(declaration) = extract_impl(&child, source, scope) {
                    declarations.push(declaration);
                }
            }
            "mod_item" => {
                if let Some(declaration) = extract_module(&child, source, scope) {
                    declarations.push(declaration);
                }
            }
            _ => {}
        }
    }
    declarations
}

fn should_include<D: Doc>(
    node: &Node<D>,
    scope: OutlineScope,
    visibility: MemberVisibility,
) -> bool {
    scope == OutlineScope::All || visibility == MemberVisibility::Inherited || has_visibility(node)
}

fn has_visibility<D: Doc>(node: &Node<D>) -> bool {
    node.children()
        .any(|child| child.kind() == "visibility_modifier")
}

fn format_function<D: Doc>(node: &Node<D>, source: &str) -> String {
    let header = match node.field("body") {
        Some(body) => &source[node.range().start..body.range().start],
        None => &source[node.range()],
    };
    normalize_declaration(header)
}

fn format_const_or_static<D: Doc>(node: &Node<D>, source: &str) -> String {
    let header = match node.field("type") {
        Some(ty) => &source[node.range().start..ty.range().end],
        None => &source[node.range()],
    };
    normalize_declaration(header)
}

fn format_struct<D: Doc>(node: &Node<D>, source: &str) -> String {
    let Some(body) = node.field("body") else {
        return normalize_declaration(&source[node.range()]);
    };
    if body.kind() != "field_declaration_list" {
        return normalize_declaration(&source[node.range()]);
    }
    let header = normalize_declaration(&source[node.range().start..body.range().start]);
    let fields: Vec<String> = body
        .children()
        .filter(|child| child.kind() == "field_declaration")
        .map(|field| format!("{},", normalize_declaration(field.text().as_ref())))
        .collect();
    format_block(&header, &fields)
}

fn format_enum<D: Doc>(node: &Node<D>, source: &str) -> String {
    let Some(body) = node.field("body") else {
        return normalize_declaration(&source[node.range()]);
    };
    let header = normalize_declaration(&source[node.range().start..body.range().start]);
    let variants: Vec<String> = body
        .children()
        .filter(|child| child.kind() == "enum_variant")
        .map(|variant| format!("{},", normalize_declaration(variant.text().as_ref())))
        .collect();
    format_block(&header, &variants)
}

fn format_trait<D: Doc>(node: &Node<D>, source: &str, scope: OutlineScope) -> String {
    let Some(body) = node.field("body") else {
        return normalize_declaration(&source[node.range()]);
    };
    let header = normalize_declaration(&source[node.range().start..body.range().start]);
    let members = extract_declarations_in(&body, source, scope, MemberVisibility::Inherited);
    format_block(&header, &members)
}

fn extract_impl<D: Doc>(node: &Node<D>, source: &str, scope: OutlineScope) -> Option<String> {
    let body = node.field("body")?;
    let visibility = if node.field("trait").is_some() {
        MemberVisibility::Inherited
    } else {
        MemberVisibility::Explicit
    };
    let members = extract_declarations_in(&body, source, scope, visibility);
    if members.is_empty() {
        return None;
    }
    let header = normalize_declaration(&source[node.range().start..body.range().start]);
    Some(format_block(&header, &members))
}

fn extract_module<D: Doc>(node: &Node<D>, source: &str, scope: OutlineScope) -> Option<String> {
    let Some(body) = node.field("body") else {
        return should_include(node, scope, MemberVisibility::Explicit)
            .then(|| normalize_declaration(&source[node.range()]));
    };
    let members = extract_declarations_in(&body, source, scope, MemberVisibility::Explicit);
    if members.is_empty() {
        return None;
    }
    let header = normalize_declaration(&source[node.range().start..body.range().start]);
    Some(format_block(&header, &members))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_scope_extracts_visible_declarations_only() {
        let source = r#"
pub const VERSION: u32 = 1;
const INTERNAL: u32 = 2;

pub struct UserId(String);

pub enum Status {
    #[allow(dead_code)]
    Active,
    Suspended { reason: String },
}

pub fn activate(id: UserId) -> Status {
    let _ = id;
    Status::Active
}

fn helper() {}
"#;

        let declarations = extract(source, OutlineScope::Public);

        assert_eq!(
            declarations,
            vec![
                "pub const VERSION: u32",
                "pub struct UserId(String);",
                "pub enum Status {\n    Active,\n    Suspended { reason: String },\n}",
                "pub fn activate(id: UserId) -> Status",
            ]
        );
    }

    #[test]
    fn all_scope_includes_private_declarations() {
        let source = r#"
const INTERNAL: u32 = 2;
fn helper(x: i32) -> i32 { x + 1 }
"#;

        let declarations = extract(source, OutlineScope::All);

        assert_eq!(
            declarations,
            vec!["const INTERNAL: u32", "fn helper(x: i32) -> i32"]
        );
    }

    #[test]
    fn impl_omits_private_methods_in_public_scope() {
        let source = r#"
pub struct Counter(u32);

impl Counter {
    pub fn new() -> Self { Self(0) }
    fn reset(&mut self) { self.0 = 0; }
}
"#;

        let declarations = extract(source, OutlineScope::Public);

        assert_eq!(
            declarations,
            vec![
                "pub struct Counter(u32);",
                "impl Counter {\n    pub fn new() -> Self\n}",
            ]
        );
    }

    #[test]
    fn multiline_signature_collapses_cleanly() {
        let source = r#"
pub fn create(
    project_dir: &Path,
    docs_dir: &Path,
) -> Result<()> {
    Ok(())
}
"#;

        let declarations = extract(source, OutlineScope::Public);

        assert_eq!(
            declarations,
            vec!["pub fn create(project_dir: &Path, docs_dir: &Path) -> Result<()>"]
        );
    }
}
