use crate::outline::format::normalize_declaration;
use crate::outline::{OutlineScope, header_before_body};
use ast_grep_core::Node;
use ast_grep_core::source::Doc;
use ast_grep_language::{LanguageExt, SupportLang};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RustItem {
    pub kind: RustItemKind,
    pub name: String,
    pub signature: String,
    pub test_only: bool,
    pub members: Vec<RustItem>,
}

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

pub(crate) fn parse(source: &str, scope: OutlineScope) -> Vec<RustItem> {
    let grep = SupportLang::Rust.ast_grep(source);
    let parser = RustParser { source, scope };
    parser.parse_items_in(&grep.root(), MemberVisibility::Explicit, false)
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum MemberVisibility {
    Explicit,
    Inherited,
}

struct RustParser<'a> {
    source: &'a str,
    scope: OutlineScope,
}

impl RustParser<'_> {
    fn parse_items_in<D: Doc>(
        &self,
        parent: &Node<D>,
        visibility: MemberVisibility,
        test_only: bool,
    ) -> Vec<RustItem> {
        let mut items = Vec::new();
        for child in parent.children() {
            let item_test_only = test_only || has_cfg_test_attribute(&child);
            let item = match child.kind().as_ref() {
                "function_item" if self.should_include(&child, visibility) => self.leaf(
                    &child,
                    RustItemKind::Function,
                    header_before_body(&child, self.source),
                    item_test_only,
                ),
                "function_signature_item" if self.should_include(&child, visibility) => self.leaf(
                    &child,
                    RustItemKind::Function,
                    normalize_declaration(child.text().as_ref()),
                    item_test_only,
                ),
                "type_item" if self.should_include(&child, visibility) => self.leaf(
                    &child,
                    RustItemKind::TypeAlias,
                    normalize_declaration(child.text().as_ref()),
                    item_test_only,
                ),
                "associated_type" if visibility == MemberVisibility::Inherited => self.leaf(
                    &child,
                    RustItemKind::AssociatedType,
                    normalize_declaration(child.text().as_ref()),
                    item_test_only,
                ),
                "const_item" if self.should_include(&child, visibility) => self.leaf(
                    &child,
                    RustItemKind::Const,
                    self.const_or_static_signature(&child),
                    item_test_only,
                ),
                "static_item" if self.should_include(&child, visibility) => self.leaf(
                    &child,
                    RustItemKind::Static,
                    self.const_or_static_signature(&child),
                    item_test_only,
                ),
                "struct_item" if self.should_include(&child, visibility) => {
                    self.parse_struct(&child, item_test_only)
                }
                "enum_item" if self.should_include(&child, visibility) => {
                    self.parse_enum(&child, item_test_only)
                }
                "trait_item" if self.should_include(&child, MemberVisibility::Explicit) => {
                    self.parse_trait(&child, item_test_only)
                }
                "impl_item" => self.parse_impl(&child, item_test_only),
                "mod_item" => self.parse_module(&child, item_test_only),
                _ => None,
            };
            if let Some(item) = item {
                items.push(item);
            }
        }
        items
    }

    fn should_include<D: Doc>(&self, node: &Node<D>, visibility: MemberVisibility) -> bool {
        self.scope == OutlineScope::All
            || visibility == MemberVisibility::Inherited
            || has_visibility_modifier(node)
    }

    fn leaf<D: Doc>(
        &self,
        node: &Node<D>,
        kind: RustItemKind,
        signature: String,
        test_only: bool,
    ) -> Option<RustItem> {
        Some(RustItem {
            kind,
            name: item_name(node)?,
            signature,
            test_only,
            members: Vec::new(),
        })
    }

    fn const_or_static_signature<D: Doc>(&self, node: &Node<D>) -> String {
        let header = match node.field("type") {
            Some(ty) => &self.source[node.range().start..ty.range().end],
            None => &self.source[node.range()],
        };
        normalize_declaration(header)
    }

    fn parse_struct<D: Doc>(&self, node: &Node<D>, test_only: bool) -> Option<RustItem> {
        let name = item_name(node)?;
        let body = node.field("body");
        let is_field_struct = body
            .as_ref()
            .is_some_and(|body| body.kind() == "field_declaration_list");
        if !is_field_struct {
            return self.leaf(
                node,
                RustItemKind::Struct,
                normalize_declaration(&self.source[node.range()]),
                test_only,
            );
        }
        let members: Vec<RustItem> = body
            .unwrap()
            .children()
            .filter(|child| child.kind() == "field_declaration")
            .filter(|child| self.should_include(child, MemberVisibility::Explicit))
            .filter_map(|field| {
                self.leaf(
                    &field,
                    RustItemKind::Field,
                    normalize_declaration(field.text().as_ref()),
                    test_only,
                )
            })
            .collect();
        Some(RustItem {
            kind: RustItemKind::Struct,
            name,
            signature: braced_signature(node, self.source, &members),
            test_only,
            members,
        })
    }

    fn parse_enum<D: Doc>(&self, node: &Node<D>, test_only: bool) -> Option<RustItem> {
        let name = item_name(node)?;
        let Some(body) = node.field("body") else {
            return self.leaf(
                node,
                RustItemKind::Enum,
                normalize_declaration(&self.source[node.range()]),
                test_only,
            );
        };
        let members: Vec<RustItem> = body
            .children()
            .filter(|child| child.kind() == "enum_variant")
            .filter_map(|variant| {
                self.leaf(
                    &variant,
                    RustItemKind::Variant,
                    normalize_declaration(variant.text().as_ref()),
                    test_only,
                )
            })
            .collect();
        Some(RustItem {
            kind: RustItemKind::Enum,
            name,
            signature: braced_signature(node, self.source, &members),
            test_only,
            members,
        })
    }

    fn parse_trait<D: Doc>(&self, node: &Node<D>, test_only: bool) -> Option<RustItem> {
        let name = item_name(node)?;
        let Some(body) = node.field("body") else {
            return self.leaf(
                node,
                RustItemKind::Trait,
                normalize_declaration(&self.source[node.range()]),
                test_only,
            );
        };
        let members = self.parse_items_in(&body, MemberVisibility::Inherited, test_only);
        Some(RustItem {
            kind: RustItemKind::Trait,
            name,
            signature: braced_signature(node, self.source, &members),
            test_only,
            members,
        })
    }

    fn parse_impl<D: Doc>(&self, node: &Node<D>, test_only: bool) -> Option<RustItem> {
        let body = node.field("body")?;
        let visibility = if node.field("trait").is_some() {
            MemberVisibility::Inherited
        } else {
            MemberVisibility::Explicit
        };
        let members = self.parse_items_in(&body, visibility, test_only);
        if members.is_empty() {
            return None;
        }
        let name = node.field("type").and_then(|ty| type_name_of(&ty))?;
        Some(RustItem {
            kind: RustItemKind::Impl,
            name,
            signature: header_before_body(node, self.source),
            test_only,
            members,
        })
    }

    fn parse_module<D: Doc>(&self, node: &Node<D>, test_only: bool) -> Option<RustItem> {
        let Some(body) = node.field("body") else {
            if self.should_include(node, MemberVisibility::Explicit) {
                return self.leaf(
                    node,
                    RustItemKind::Module,
                    normalize_declaration(&self.source[node.range()]),
                    test_only,
                );
            }
            return None;
        };
        let members = self.parse_items_in(&body, MemberVisibility::Explicit, test_only);
        if members.is_empty() {
            return None;
        }
        Some(RustItem {
            kind: RustItemKind::Module,
            name: item_name(node)?,
            signature: braced_signature(node, self.source, &members),
            test_only,
            members,
        })
    }
}

fn type_name_of<D: Doc>(node: &Node<D>) -> Option<String> {
    match node.kind().as_ref() {
        "type_identifier" => Some(node.text().to_string()),
        "generic_type" => node.field("type").and_then(|inner| type_name_of(&inner)),
        "scoped_type_identifier" => node.field("name").and_then(|inner| type_name_of(&inner)),
        _ => None,
    }
}

fn braced_signature<D: Doc>(node: &Node<D>, source: &str, members: &[RustItem]) -> String {
    let header = header_before_body(node, source);
    if members.is_empty() {
        format!("{} {{}}", header)
    } else {
        header
    }
}

fn item_name<D: Doc>(node: &Node<D>) -> Option<String> {
    node.field("name").map(|name| name.text().to_string())
}

fn has_visibility_modifier<D: Doc>(node: &Node<D>) -> bool {
    node.children()
        .any(|child| child.kind() == "visibility_modifier")
}

fn has_cfg_test_attribute<D: Doc>(node: &Node<D>) -> bool {
    for sibling in node.prev_all() {
        match sibling.kind().as_ref() {
            "attribute_item" => {
                let text = sibling.text();
                let text: &str = text.as_ref();
                if text
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect::<String>()
                    == "#[cfg(test)]"
                {
                    return true;
                }
            }
            "line_comment" | "block_comment" => continue,
            _ => break,
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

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
