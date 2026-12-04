use super::format::normalize_declaration;
use super::{Declaration, OutlineScope, header_before_body};
use ast_grep_core::Node;
use ast_grep_core::source::Doc;
use ast_grep_language::{LanguageExt, SupportLang};

#[allow(dead_code)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RustItem {
    pub kind: RustItemKind,
    pub name: String,
    pub signature: String,
    pub test_only: bool,
    pub members: Vec<RustItem>,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RustItemKind {
    Function,
    Struct,
    Field,
    Enum,
    Variant,
    TypeAlias,
    AssociatedType,
    Const,
    Static,
    Trait,
    Impl,
    Module,
}

#[allow(dead_code)]
pub(crate) fn parse(_source: &str, _scope: OutlineScope) -> Vec<RustItem> {
    Vec::new()
}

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

    fn item(kind: RustItemKind, name: &str, members: Vec<RustItem>) -> RustItem {
        RustItem {
            kind,
            name: name.to_string(),
            signature: String::new(),
            test_only: false,
            members,
        }
    }

    fn without_signatures(mut items: Vec<RustItem>) -> Vec<RustItem> {
        for item in &mut items {
            item.signature = String::new();
            item.members = without_signatures(std::mem::take(&mut item.members));
        }
        items
    }

    #[test]
    fn parse_classifies_top_level_items() {
        let source = r#"
pub const VERSION: u32 = 1;
pub static NAME: &str = "documu";
pub struct UserId(String);
pub enum Status {
    Active,
}
pub type TaskResult<T> = Result<T, Error>;
pub trait Install {}
pub fn activate() {}
pub mod schema;
"#;

        let items = parse(source, OutlineScope::Public);

        assert_eq!(
            without_signatures(items),
            vec![
                item(RustItemKind::Const, "VERSION", vec![]),
                item(RustItemKind::Static, "NAME", vec![]),
                item(RustItemKind::Struct, "UserId", vec![]),
                item(
                    RustItemKind::Enum,
                    "Status",
                    vec![item(RustItemKind::Variant, "Active", vec![])],
                ),
                item(RustItemKind::TypeAlias, "TaskResult", vec![]),
                item(RustItemKind::Trait, "Install", vec![]),
                item(RustItemKind::Function, "activate", vec![]),
                item(RustItemKind::Module, "schema", vec![]),
            ]
        );
    }

    #[test]
    fn parse_nests_struct_fields() {
        let source = r#"
pub struct User {
    pub name: String,
    pub age: u32,
}
"#;

        let items = parse(source, OutlineScope::Public);

        assert_eq!(
            without_signatures(items),
            vec![item(
                RustItemKind::Struct,
                "User",
                vec![
                    item(RustItemKind::Field, "name", vec![]),
                    item(RustItemKind::Field, "age", vec![]),
                ],
            )]
        );
    }

    #[test]
    fn parse_filters_private_fields_in_public_scope_and_includes_them_in_all_scope() {
        let source = r#"
pub struct User {
    pub name: String,
    age: u32,
}
"#;

        let public_items = parse(source, OutlineScope::Public);
        let all_items = parse(source, OutlineScope::All);

        assert_eq!(
            without_signatures(public_items),
            vec![item(
                RustItemKind::Struct,
                "User",
                vec![item(RustItemKind::Field, "name", vec![])],
            )]
        );
        assert_eq!(
            without_signatures(all_items),
            vec![item(
                RustItemKind::Struct,
                "User",
                vec![
                    item(RustItemKind::Field, "name", vec![]),
                    item(RustItemKind::Field, "age", vec![]),
                ],
            )]
        );
    }

    #[test]
    fn parse_nests_trait_members() {
        let source = r#"
pub trait Install {
    fn install(&self);
    type Error;
    const MAX: u32;
}
"#;

        let items = parse(source, OutlineScope::Public);

        assert_eq!(
            without_signatures(items),
            vec![item(
                RustItemKind::Trait,
                "Install",
                vec![
                    item(RustItemKind::Function, "install", vec![]),
                    item(RustItemKind::AssociatedType, "Error", vec![]),
                    item(RustItemKind::Const, "MAX", vec![]),
                ],
            )]
        );
    }

    #[test]
    fn parse_nests_inherent_and_trait_impl_members() {
        let source = r#"
pub struct Counter(u32);

impl Counter {
    pub fn new() -> Self {
        Self(0)
    }
}

impl Display for Counter {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}
"#;

        let items = parse(source, OutlineScope::Public);

        assert_eq!(
            without_signatures(items),
            vec![
                item(RustItemKind::Struct, "Counter", vec![]),
                item(
                    RustItemKind::Impl,
                    "Counter",
                    vec![item(RustItemKind::Function, "new", vec![])],
                ),
                item(
                    RustItemKind::Impl,
                    "Counter",
                    vec![item(RustItemKind::Function, "fmt", vec![])],
                ),
            ]
        );
    }

    #[test]
    fn parse_names_impls_after_the_implemented_type_without_generics() {
        let source = r#"
pub struct Foo<T>(T);

impl<T> Foo<T> {
    pub fn new() {}
}

impl<T> Display for Foo<T> {
    fn fmt(&self) {}
}

impl<T> foo::Bar<T> {
    pub fn build() {}
}
"#;

        let items = parse(source, OutlineScope::Public);

        assert_eq!(
            without_signatures(items),
            vec![
                item(RustItemKind::Struct, "Foo", vec![]),
                item(
                    RustItemKind::Impl,
                    "Foo",
                    vec![item(RustItemKind::Function, "new", vec![])],
                ),
                item(
                    RustItemKind::Impl,
                    "Foo",
                    vec![item(RustItemKind::Function, "fmt", vec![])],
                ),
                item(
                    RustItemKind::Impl,
                    "Bar",
                    vec![item(RustItemKind::Function, "build", vec![])],
                ),
            ]
        );
    }

    #[test]
    fn parse_marks_cfg_test_items_and_their_members_as_test_only() {
        let source = r#"
#[cfg(test)]
// テスト用のモジュール
mod tests {
    fn helper() {}
}

fn production() {}
"#;

        let items = parse(source, OutlineScope::All);

        assert_eq!(
            without_signatures(items),
            vec![
                RustItem {
                    test_only: true,
                    ..item(
                        RustItemKind::Module,
                        "tests",
                        vec![RustItem {
                            test_only: true,
                            ..item(RustItemKind::Function, "helper", vec![])
                        }],
                    )
                },
                item(RustItemKind::Function, "production", vec![]),
            ]
        );
    }

    #[test]
    fn parse_filters_private_items_in_public_scope() {
        let source = r#"
pub fn public_fn() {}
fn private_fn() {}
pub struct Pub;
struct Priv;
"#;

        let items = parse(source, OutlineScope::Public);

        assert_eq!(
            without_signatures(items),
            vec![
                item(RustItemKind::Function, "public_fn", vec![]),
                item(RustItemKind::Struct, "Pub", vec![]),
            ]
        );
    }

    #[test]
    fn parse_includes_private_items_in_all_scope() {
        let source = r#"
pub fn public_fn() {}
fn private_fn() {}
pub struct Pub;
struct Priv;
"#;

        let items = parse(source, OutlineScope::All);

        assert_eq!(
            without_signatures(items),
            vec![
                item(RustItemKind::Function, "public_fn", vec![]),
                item(RustItemKind::Function, "private_fn", vec![]),
                item(RustItemKind::Struct, "Pub", vec![]),
                item(RustItemKind::Struct, "Priv", vec![]),
            ]
        );
    }

    #[test]
    fn parse_omits_memberless_impls_and_inline_modules() {
        let source = r#"
pub struct Counter(u32);

impl Counter {
    fn private_method(&mut self) {}
}

pub mod empty {}

pub mod schema;
"#;

        let items = parse(source, OutlineScope::Public);

        assert_eq!(
            without_signatures(items),
            vec![
                item(RustItemKind::Struct, "Counter", vec![]),
                item(RustItemKind::Module, "schema", vec![]),
            ]
        );
    }

    #[test]
    fn parse_keeps_signatures_without_member_trailing_commas() {
        let source = r#"
pub const VERSION: u32 = 1;

pub fn activate(id: UserId) -> Status {
    Status::Active
}

pub struct UserId(String);

pub enum Status {
    Suspended { reason: String },
}

pub mod schema;
"#;

        let items = parse(source, OutlineScope::Public);

        let signatures: Vec<&str> = items.iter().map(|item| item.signature.as_str()).collect();
        assert_eq!(
            signatures,
            vec![
                "pub const VERSION: u32",
                "pub fn activate(id: UserId) -> Status",
                "pub struct UserId(String);",
                "pub enum Status",
                "pub mod schema;",
            ]
        );
        let enum_item = &items[3];
        assert_eq!(
            enum_item.members[0].signature,
            "Suspended { reason: String }"
        );
    }
}
