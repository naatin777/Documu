use super::OutlineScope;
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
                if let Some(declaration) = extract_function(&child, source, scope, visibility) {
                    declarations.push(declaration);
                }
            }
            "function_signature_item" => {
                if should_include(&child, scope, visibility) {
                    declarations.push(collapse_signature(child.text().as_ref()));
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
                    declarations.push(collapse_signature(child.text().as_ref()));
                }
            }
            "associated_type" => {
                if visibility == MemberVisibility::Inherited {
                    declarations.push(collapse_signature(child.text().as_ref()));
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

fn extract_function<D: Doc>(
    node: &Node<D>,
    source: &str,
    scope: OutlineScope,
    visibility: MemberVisibility,
) -> Option<String> {
    let test = has_test_attribute(node);
    if !test && !should_include(node, scope, visibility) {
        return None;
    }
    let header = match node.field("body") {
        Some(body) => &source[node.range().start..body.range().start],
        None => &source[node.range()],
    };
    let signature = collapse_signature(header);
    Some(if test {
        format!("#[test] {signature}")
    } else {
        signature
    })
}

fn format_const_or_static<D: Doc>(node: &Node<D>, source: &str) -> String {
    let header = match node.field("type") {
        Some(ty) => &source[node.range().start..ty.range().end],
        None => &source[node.range()],
    };
    collapse_signature(header)
}

fn format_struct<D: Doc>(node: &Node<D>, source: &str) -> String {
    let Some(body) = node.field("body") else {
        return collapse_signature(&source[node.range()]);
    };
    if body.kind() != "field_declaration_list" {
        return collapse_signature(&source[node.range()]);
    }
    let header = collapse_signature(&source[node.range().start..body.range().start]);
    let fields: Vec<String> = body
        .children()
        .filter(|child| child.kind() == "field_declaration")
        .map(|field| format!("{},", collapse_signature(field.text().as_ref())))
        .collect();
    format_block(&header, &fields)
}

fn format_enum<D: Doc>(node: &Node<D>, source: &str) -> String {
    let Some(body) = node.field("body") else {
        return collapse_signature(&source[node.range()]);
    };
    let header = collapse_signature(&source[node.range().start..body.range().start]);
    let variants: Vec<String> = body
        .children()
        .filter(|child| child.kind() == "enum_variant")
        .map(|variant| format!("{},", collapse_signature(variant.text().as_ref())))
        .collect();
    format_block(&header, &variants)
}

fn format_trait<D: Doc>(node: &Node<D>, source: &str, scope: OutlineScope) -> String {
    let Some(body) = node.field("body") else {
        return collapse_signature(&source[node.range()]);
    };
    let header = collapse_signature(&source[node.range().start..body.range().start]);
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
    let header = collapse_signature(&source[node.range().start..body.range().start]);
    Some(format_block(&header, &members))
}

fn extract_module<D: Doc>(node: &Node<D>, source: &str, scope: OutlineScope) -> Option<String> {
    let Some(body) = node.field("body") else {
        return should_include(node, scope, MemberVisibility::Explicit)
            .then(|| collapse_signature(&source[node.range()]));
    };
    let members = extract_declarations_in(&body, source, scope, MemberVisibility::Explicit);
    if members.is_empty() {
        return None;
    }
    let header = collapse_signature(&source[node.range().start..body.range().start]);
    Some(format_block(&header, &members))
}

fn format_block(header: &str, members: &[String]) -> String {
    if members.is_empty() {
        return format!("{header} {{}}");
    }
    let mut lines = vec![format!("{header} {{")];
    for member in members {
        for line in member.lines() {
            lines.push(format!("    {line}"));
        }
    }
    lines.push("}".to_string());
    lines.join("\n")
}

fn has_test_attribute<D: Doc>(function: &Node<D>) -> bool {
    for sibling in function.prev_all() {
        let kind = sibling.kind();
        if kind == "line_comment" || kind == "block_comment" {
            continue;
        }
        if kind != "attribute_item" {
            break;
        }
        let text = sibling.text();
        let inner = text.trim_start_matches('#').trim_start_matches('[').trim();
        let path_end = inner.find(['(', ' ', ']']).unwrap_or(inner.len());
        let path = &inner[..path_end];
        if path == "test" || path.ends_with("::test") || path == "rstest" {
            return true;
        }
    }
    false
}

fn collapse_signature(text: &str) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed
        .replace("( ", "(")
        .replace(" )", ")")
        .replace(",)", ")")
        .replace(", }", " }")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_and_tests_scope_extracts_public_items_and_tests_only() {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    // comment between attribute and fn
    fn activates_user() {
        let _ = activate(UserId("a".into()));
    }
}
"#;

        let items = extract(source, OutlineScope::PublicAndTests);

        assert_eq!(
            items,
            vec![
                "pub const VERSION: u32",
                "pub struct UserId(String);",
                "pub enum Status {\n    Active,\n    Suspended { reason: String },\n}",
                "pub fn activate(id: UserId) -> Status",
                "mod tests {\n    #[test] fn activates_user()\n}",
            ]
        );
    }

    #[test]
    fn all_scope_includes_private_items() {
        let source = r#"
const INTERNAL: u32 = 2;
fn helper(x: i32) -> i32 { x + 1 }
"#;

        let items = extract(source, OutlineScope::All);

        assert_eq!(
            items,
            vec!["const INTERNAL: u32", "fn helper(x: i32) -> i32"]
        );
    }

    #[test]
    fn impl_omits_private_methods_in_public_and_tests_scope() {
        let source = r#"
pub struct Counter(u32);

impl Counter {
    pub fn new() -> Self { Self(0) }
    fn reset(&mut self) { self.0 = 0; }
}
"#;

        let items = extract(source, OutlineScope::PublicAndTests);

        assert_eq!(
            items,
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

        let items = extract(source, OutlineScope::PublicAndTests);

        assert_eq!(
            items,
            vec!["pub fn create(project_dir: &Path, docs_dir: &Path) -> Result<()>"]
        );
    }
}
