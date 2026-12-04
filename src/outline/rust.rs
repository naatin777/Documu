use super::format::normalize_declaration;
use super::{Declaration, OutlineScope, header_before_body};
use ast_grep_core::Node;
use ast_grep_core::source::Doc;
use ast_grep_language::{LanguageExt, SupportLang};

#[derive(Clone, Copy, Eq, PartialEq)]
enum MemberVisibility {
    Explicit,
    Inherited,
}

struct RustExtractor<'a> {
    source: &'a str,
    scope: OutlineScope,
}

pub(super) fn extract(source: &str, scope: OutlineScope) -> Vec<Declaration> {
    let grep = SupportLang::Rust.ast_grep(source);
    let extractor = RustExtractor { source, scope };
    extractor.extract_declarations_in(&grep.root(), MemberVisibility::Explicit)
}

impl RustExtractor<'_> {
    fn extract_declarations_in<D: Doc>(
        &self,
        parent: &Node<D>,
        visibility: MemberVisibility,
    ) -> Vec<Declaration> {
        let mut declarations = Vec::new();
        for child in parent.children() {
            match child.kind().as_ref() {
                "function_item" => {
                    if self.should_include(&child, visibility) {
                        declarations
                            .push(Declaration::new(header_before_body(&child, self.source)));
                    }
                }
                "function_signature_item" | "type_item" => {
                    if self.should_include(&child, visibility) {
                        declarations.push(Declaration::new(normalize_declaration(
                            child.text().as_ref(),
                        )));
                    }
                }
                "struct_item" => {
                    if self.should_include(&child, visibility) {
                        declarations.push(self.extract_struct(&child));
                    }
                }
                "enum_item" => {
                    if self.should_include(&child, visibility) {
                        declarations.push(self.extract_enum(&child));
                    }
                }
                "associated_type" => {
                    if visibility == MemberVisibility::Inherited {
                        declarations.push(Declaration::new(normalize_declaration(
                            child.text().as_ref(),
                        )));
                    }
                }
                "const_item" | "static_item" => {
                    if self.should_include(&child, visibility) {
                        declarations.push(self.extract_const_or_static(&child));
                    }
                }
                "trait_item" => {
                    if self.should_include(&child, MemberVisibility::Explicit) {
                        declarations.push(self.extract_trait(&child));
                    }
                }
                "impl_item" => {
                    if let Some(declaration) = self.extract_impl(&child) {
                        declarations.push(declaration);
                    }
                }
                "mod_item" => {
                    if let Some(declaration) = self.extract_module(&child) {
                        declarations.push(declaration);
                    }
                }
                _ => {}
            }
        }
        declarations
    }

    fn should_include<D: Doc>(&self, node: &Node<D>, visibility: MemberVisibility) -> bool {
        self.scope == OutlineScope::All
            || visibility == MemberVisibility::Inherited
            || has_visibility_modifier(node)
    }

    fn extract_const_or_static<D: Doc>(&self, node: &Node<D>) -> Declaration {
        let header = match node.field("type") {
            Some(ty) => &self.source[node.range().start..ty.range().end],
            None => &self.source[node.range()],
        };
        Declaration::new(normalize_declaration(header))
    }

    fn extract_struct<D: Doc>(&self, node: &Node<D>) -> Declaration {
        let Some(body) = node.field("body") else {
            return Declaration::new(normalize_declaration(&self.source[node.range()]));
        };
        if body.kind() != "field_declaration_list" {
            return Declaration::new(normalize_declaration(&self.source[node.range()]));
        }
        let header = header_before_body(node, self.source);
        let fields = body
            .children()
            .filter(|child| child.kind() == "field_declaration")
            .map(|field| {
                Declaration::new(format!("{},", normalize_declaration(field.text().as_ref())))
            })
            .collect();
        Declaration::with_members(header, fields)
    }

    fn extract_enum<D: Doc>(&self, node: &Node<D>) -> Declaration {
        let Some(body) = node.field("body") else {
            return Declaration::new(normalize_declaration(&self.source[node.range()]));
        };
        let header = header_before_body(node, self.source);
        let variants = body
            .children()
            .filter(|child| child.kind() == "enum_variant")
            .map(|variant| {
                Declaration::new(format!(
                    "{},",
                    normalize_declaration(variant.text().as_ref())
                ))
            })
            .collect();
        Declaration::with_members(header, variants)
    }

    fn extract_trait<D: Doc>(&self, node: &Node<D>) -> Declaration {
        let Some(body) = node.field("body") else {
            return Declaration::new(normalize_declaration(&self.source[node.range()]));
        };
        let header = header_before_body(node, self.source);
        let members = self.extract_declarations_in(&body, MemberVisibility::Inherited);
        Declaration::with_members(header, members)
    }

    fn extract_impl<D: Doc>(&self, node: &Node<D>) -> Option<Declaration> {
        let body = node.field("body")?;
        let visibility = if node.field("trait").is_some() {
            MemberVisibility::Inherited
        } else {
            MemberVisibility::Explicit
        };
        let members = self.extract_declarations_in(&body, visibility);
        if members.is_empty() {
            return None;
        }
        Some(Declaration::with_members(
            header_before_body(node, self.source),
            members,
        ))
    }

    fn extract_module<D: Doc>(&self, node: &Node<D>) -> Option<Declaration> {
        let Some(body) = node.field("body") else {
            return self
                .should_include(node, MemberVisibility::Explicit)
                .then(|| Declaration::new(normalize_declaration(&self.source[node.range()])));
        };
        let members = self.extract_declarations_in(&body, MemberVisibility::Explicit);
        if members.is_empty() {
            return None;
        }
        Some(Declaration::with_members(
            header_before_body(node, self.source),
            members,
        ))
    }
}

fn has_visibility_modifier<D: Doc>(node: &Node<D>) -> bool {
    node.children()
        .any(|child| child.kind() == "visibility_modifier")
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
                Declaration::new("pub const VERSION: u32"),
                Declaration::new("pub struct UserId(String);"),
                Declaration::with_members(
                    "pub enum Status",
                    vec![
                        Declaration::new("Active,"),
                        Declaration::new("Suspended { reason: String },"),
                    ],
                ),
                Declaration::new("pub fn activate(id: UserId) -> Status"),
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
            vec![
                Declaration::new("const INTERNAL: u32"),
                Declaration::new("fn helper(x: i32) -> i32"),
            ]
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
                Declaration::new("pub struct Counter(u32);"),
                Declaration::with_members(
                    "impl Counter",
                    vec![Declaration::new("pub fn new() -> Self")],
                ),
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
            vec![Declaration::new(
                "pub fn create(project_dir: &Path, docs_dir: &Path) -> Result<()>"
            )]
        );
    }
}
