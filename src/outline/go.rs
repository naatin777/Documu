use super::format::normalize_declaration;
use super::{Declaration, OutlineScope, header_before_body};
use ast_grep_core::Node;
use ast_grep_core::source::Doc;
use ast_grep_language::{LanguageExt, SupportLang};

#[derive(Clone, Copy, Eq, PartialEq)]
enum ValueDeclarationKind {
    Const,
    Var,
}

impl ValueDeclarationKind {
    fn keyword(self) -> &'static str {
        match self {
            Self::Const => "const",
            Self::Var => "var",
        }
    }

    fn spec_node_kind(self) -> &'static str {
        match self {
            Self::Const => "const_spec",
            Self::Var => "var_spec",
        }
    }

    fn spec_list_node_kind(self) -> &'static str {
        match self {
            Self::Const => "const_spec_list",
            Self::Var => "var_spec_list",
        }
    }
}

struct GoExtractor<'a> {
    source: &'a str,
    scope: OutlineScope,
}

pub(super) fn extract(source: &str, scope: OutlineScope) -> Vec<Declaration> {
    let grep = SupportLang::Go.ast_grep(source);
    let extractor = GoExtractor { source, scope };
    extractor.extract_declarations_in(&grep.root())
}

impl GoExtractor<'_> {
    fn extract_declarations_in<D: Doc>(&self, parent: &Node<D>) -> Vec<Declaration> {
        let mut declarations = Vec::new();
        for child in parent.children() {
            match child.kind().as_ref() {
                "function_declaration" | "method_declaration" => {
                    if let Some(declaration) = self.extract_function_or_method(&child) {
                        declarations.push(declaration);
                    }
                }
                "type_declaration" => {
                    declarations.extend(self.extract_type_declaration(&child));
                }
                "const_declaration" => {
                    declarations.extend(
                        self.extract_value_declaration(&child, ValueDeclarationKind::Const),
                    );
                }
                "var_declaration" => {
                    declarations
                        .extend(self.extract_value_declaration(&child, ValueDeclarationKind::Var));
                }
                _ => {}
            }
        }
        declarations
    }

    fn should_include_name(&self, name: &str) -> bool {
        self.scope == OutlineScope::All || is_exported_name(name)
    }

    fn extract_function_or_method<D: Doc>(&self, node: &Node<D>) -> Option<Declaration> {
        let name = node.field("name")?;
        if !self.should_include_name(name.text().as_ref()) {
            return None;
        }
        Some(Declaration::new(header_before_body(node, self.source)))
    }

    fn extract_type_declaration<D: Doc>(&self, node: &Node<D>) -> Vec<Declaration> {
        let mut declarations = Vec::new();
        for child in node.children() {
            match child.kind().as_ref() {
                "type_spec" => {
                    if let Some(declaration) = self.extract_type_spec(&child) {
                        declarations.push(declaration);
                    }
                }
                "type_alias" => {
                    if let Some(declaration) = self.extract_type_alias(&child) {
                        declarations.push(declaration);
                    }
                }
                _ => {}
            }
        }
        declarations
    }

    fn extract_type_alias<D: Doc>(&self, node: &Node<D>) -> Option<Declaration> {
        let name = node.field("name")?;
        if !self.should_include_name(name.text().as_ref()) {
            return None;
        }
        Some(Declaration::new(format!(
            "type {}",
            normalize_declaration(node.text().as_ref())
        )))
    }

    fn extract_type_spec<D: Doc>(&self, node: &Node<D>) -> Option<Declaration> {
        let name = node.field("name")?;
        if !self.should_include_name(name.text().as_ref()) {
            return None;
        }
        let Some(type_node) = node.field("type") else {
            return Some(Declaration::new(format!(
                "type {}",
                normalize_declaration(node.text().as_ref())
            )));
        };
        match type_node.kind().as_ref() {
            "struct_type" => {
                let spec_header = normalize_declaration(
                    &self.source[node.range().start..type_node.range().start],
                );
                Some(self.extract_struct(&format!("type {spec_header} struct"), &type_node))
            }
            "interface_type" => {
                let spec_header = normalize_declaration(
                    &self.source[node.range().start..type_node.range().start],
                );
                Some(self.extract_interface(&format!("type {spec_header} interface"), &type_node))
            }
            _ => Some(Declaration::new(format!(
                "type {}",
                normalize_declaration(node.text().as_ref())
            ))),
        }
    }

    fn extract_struct<D: Doc>(&self, header: &str, struct_node: &Node<D>) -> Declaration {
        let Some(field_list) = struct_node
            .children()
            .find(|child| child.kind() == "field_declaration_list")
        else {
            return Declaration::with_members(header, Vec::new());
        };
        let mut fields = Vec::new();
        for child in field_list.children() {
            if child.kind() != "field_declaration" {
                continue;
            }
            if let Some(field) = self.extract_struct_field(&child) {
                fields.push(field);
            }
        }
        Declaration::with_members(header, fields)
    }

    fn extract_struct_field<D: Doc>(&self, field: &Node<D>) -> Option<Declaration> {
        if self.scope == OutlineScope::All {
            return Some(Declaration::new(normalize_declaration(
                field.text().as_ref(),
            )));
        }

        let names: Vec<String> = field
            .children()
            .filter(|child| child.kind() == "field_identifier")
            .map(|child| child.text().into_owned())
            .collect();

        if names.is_empty() {
            let type_node = field.field("type")?;
            let embedded_name = self.embedded_type_name(&type_node)?;
            if !is_exported_name(embedded_name) {
                return None;
            }
            return Some(Declaration::new(normalize_declaration(
                field.text().as_ref(),
            )));
        }

        if names.iter().all(|name| is_exported_name(name)) {
            return Some(Declaration::new(normalize_declaration(
                field.text().as_ref(),
            )));
        }

        let exported: Vec<&str> = names
            .iter()
            .map(String::as_str)
            .filter(|name| is_exported_name(name))
            .collect();
        if exported.is_empty() {
            return None;
        }

        let mut parts = vec![exported.join(", ")];
        if let Some(type_node) = field.field("type") {
            parts.push(normalize_declaration(type_node.text().as_ref()));
        }
        if let Some(tag) = field.field("tag") {
            parts.push(normalize_declaration(tag.text().as_ref()));
        }
        Some(Declaration::new(parts.join(" ")))
    }

    fn extract_interface<D: Doc>(&self, header: &str, interface_node: &Node<D>) -> Declaration {
        let members = interface_node
            .children()
            .filter(|child| matches!(child.kind().as_ref(), "method_elem" | "type_elem"))
            .map(|member| Declaration::new(normalize_declaration(member.text().as_ref())))
            .collect();
        Declaration::with_members(header, members)
    }

    fn extract_value_declaration<D: Doc>(
        &self,
        node: &Node<D>,
        kind: ValueDeclarationKind,
    ) -> Vec<Declaration> {
        let mut declarations = Vec::new();
        for child in node.children() {
            if child.kind() == kind.spec_node_kind() {
                if let Some(declaration) = self.extract_value_spec(&child, kind) {
                    declarations.push(declaration);
                }
            } else if child.kind() == kind.spec_list_node_kind() {
                declarations.extend(self.extract_value_declaration(&child, kind));
            }
        }
        declarations
    }

    fn extract_value_spec<D: Doc>(
        &self,
        spec: &Node<D>,
        kind: ValueDeclarationKind,
    ) -> Option<Declaration> {
        let names: Vec<String> = spec
            .children()
            .filter(|child| child.kind() == "identifier")
            .map(|child| child.text().into_owned())
            .filter(|name| self.should_include_name(name))
            .collect();
        if names.is_empty() {
            return None;
        }
        let mut signature = format!("{} {}", kind.keyword(), names.join(", "));
        if let Some(type_node) = spec.field("type") {
            signature.push(' ');
            signature.push_str(&normalize_declaration(type_node.text().as_ref()));
        }
        Some(Declaration::new(signature))
    }

    fn embedded_type_name<D: Doc>(&self, type_node: &Node<D>) -> Option<&str> {
        match type_node.kind().as_ref() {
            "type_identifier" => Some(&self.source[type_node.range()]),
            "qualified_type" => type_node
                .field("name")
                .map(|name| &self.source[name.range()]),
            "pointer_type" => type_node
                .children()
                .find(|child| child.kind() != "*")
                .and_then(|inner| self.embedded_type_name(&inner)),
            "generic_type" => type_node
                .field("type")
                .and_then(|inner| self.embedded_type_name(&inner)),
            _ => None,
        }
    }
}

fn is_exported_name(name: &str) -> bool {
    name.chars().next().is_some_and(char::is_uppercase)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_scope_extracts_exported_declarations_only() {
        let source = r#"
package auth

import "context"

const MaxRetries int = 3
const internalLimit = 10

const (
	StatusActive Status = iota
	statusHidden
)

var (
	ErrNotFound = newError("not found")
	defaultSalt = "secret"
)

type UserID string
type AliasID = UserID
type internalState int

type (
	Status int
	secret string
)

type User struct {
	ID string `json:"id"`
	PublicName, internalNote string
	*Base
	io.Reader
	internalEmbed
	passwordHash string
}

type Repository[T any] interface {
	io.Closer
	FindByID(ctx context.Context, id UserID) (*T, error)
}

func NewUser(id UserID) *User {
	return &User{ID: string(id)}
}

func (u *User) DisplayName() string {
	return u.PublicName
}

func (u *User) reset() {}

func helper() {}
"#;

        let declarations = extract(source, OutlineScope::Public);

        assert_eq!(
            declarations,
            vec![
                Declaration::new("const MaxRetries int"),
                Declaration::new("const StatusActive Status"),
                Declaration::new("var ErrNotFound"),
                Declaration::new("type UserID string"),
                Declaration::new("type AliasID = UserID"),
                Declaration::new("type Status int"),
                Declaration::with_members(
                    "type User struct",
                    vec![
                        Declaration::new("ID string `json:\"id\"`"),
                        Declaration::new("PublicName string"),
                        Declaration::new("*Base"),
                        Declaration::new("io.Reader"),
                    ],
                ),
                Declaration::with_members(
                    "type Repository[T any] interface",
                    vec![
                        Declaration::new("io.Closer"),
                        Declaration::new("FindByID(ctx context.Context, id UserID) (*T, error)"),
                    ],
                ),
                Declaration::new("func NewUser(id UserID) *User"),
                Declaration::new("func (u *User) DisplayName() string"),
            ]
        );
    }

    #[test]
    fn all_scope_includes_unexported_declarations_and_fields() {
        let source = r#"
package auth

const internalLimit = 10

type box struct {
	value int
	internalEmbed
}

func (b *box) reset() {}

func helper(x int) int {
	return x + 1
}
"#;

        let declarations = extract(source, OutlineScope::All);

        assert_eq!(
            declarations,
            vec![
                Declaration::new("const internalLimit"),
                Declaration::with_members(
                    "type box struct",
                    vec![
                        Declaration::new("value int"),
                        Declaration::new("internalEmbed"),
                    ],
                ),
                Declaration::new("func (b *box) reset()"),
                Declaration::new("func helper(x int) int"),
            ]
        );
    }

    #[test]
    fn handles_empty_struct_empty_interface_and_generics() {
        let source = r#"
package generic

type Empty struct{}
type Any interface{}
type Ordered interface {
	~int | ~float64 | ~string
}
type Box[T comparable] struct {
	*pkg.Base
	Cache[string, T]
	*pkg.internalBase
	internalCache[T]
	Value T
}
func (b *Box[T]) Get(key string) (value T, ok bool) {
	return b.Value, true
}
func Map[T any, U any](
	items []T,
	fn func(T) U,
) []U {
	return nil
}
"#;

        let declarations = extract(source, OutlineScope::Public);

        assert_eq!(
            declarations,
            vec![
                Declaration::new("type Empty struct {}"),
                Declaration::new("type Any interface {}"),
                Declaration::with_members(
                    "type Ordered interface",
                    vec![Declaration::new("~int | ~float64 | ~string")],
                ),
                Declaration::with_members(
                    "type Box[T comparable] struct",
                    vec![
                        Declaration::new("*pkg.Base"),
                        Declaration::new("Cache[string, T]"),
                        Declaration::new("Value T"),
                    ],
                ),
                Declaration::new("func (b *Box[T]) Get(key string) (value T, ok bool)"),
                Declaration::new("func Map[T any, U any](items []T, fn func(T) U) []U"),
            ]
        );
    }
}
