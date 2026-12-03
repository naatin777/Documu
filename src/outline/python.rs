use super::format::normalize_declaration;
use super::{Declaration, OutlineScope, header_before_body};
use ast_grep_core::Node;
use ast_grep_core::source::Doc;
use ast_grep_language::{LanguageExt, SupportLang};

#[derive(Clone, Copy, Eq, PartialEq)]
enum DeclarationContext {
    Module,
    Class,
}

struct DecoratorPrefix {
    text: String,
}

impl DecoratorPrefix {
    fn none() -> Self {
        Self {
            text: String::new(),
        }
    }

    fn from_decorated_definition<D: Doc>(node: &Node<D>) -> Self {
        let decorators: Vec<String> = node
            .children()
            .filter(|child| child.kind() == "decorator")
            .map(|decorator| normalize_declaration(decorator.text().as_ref()))
            .collect();
        Self {
            text: decorators.join(" "),
        }
    }

    fn apply(&self, header: &str) -> String {
        if self.text.is_empty() {
            header.to_string()
        } else {
            format!("{} {header}", self.text)
        }
    }
}

struct PythonExtractor<'a> {
    source: &'a str,
    scope: OutlineScope,
}

pub(super) fn extract(source: &str, scope: OutlineScope) -> Vec<Declaration> {
    let grep = SupportLang::Python.ast_grep(source);
    let extractor = PythonExtractor { source, scope };
    extractor.extract_declarations_in(&grep.root(), DeclarationContext::Module)
}

impl PythonExtractor<'_> {
    fn extract_declarations_in<D: Doc>(
        &self,
        parent: &Node<D>,
        context: DeclarationContext,
    ) -> Vec<Declaration> {
        let mut declarations = Vec::new();
        for child in parent.children() {
            match child.kind().as_ref() {
                "function_definition" => {
                    if let Some(declaration) =
                        self.extract_function(&child, &DecoratorPrefix::none())
                    {
                        declarations.push(declaration);
                    }
                }
                "class_definition" => {
                    if let Some(declaration) = self.extract_class(&child, &DecoratorPrefix::none())
                    {
                        declarations.push(declaration);
                    }
                }
                "decorated_definition" => {
                    if let Some(declaration) = self.extract_decorated_definition(&child) {
                        declarations.push(declaration);
                    }
                }
                "type_alias_statement" => {
                    if let Some(declaration) = self.extract_type_alias(&child) {
                        declarations.push(declaration);
                    }
                }
                "expression_statement" => {
                    if let Some(assignment) =
                        child.children().find(|inner| inner.kind() == "assignment")
                        && let Some(declaration) = self.extract_assignment(&assignment, context)
                    {
                        declarations.push(declaration);
                    }
                }
                _ => {}
            }
        }
        declarations
    }

    fn should_include_name(&self, name: &str) -> bool {
        self.scope == OutlineScope::All || is_public_name(name)
    }

    fn extract_decorated_definition<D: Doc>(&self, node: &Node<D>) -> Option<Declaration> {
        let definition = node.field("definition")?;
        let decorators = DecoratorPrefix::from_decorated_definition(node);
        match definition.kind().as_ref() {
            "function_definition" => self.extract_function(&definition, &decorators),
            "class_definition" => self.extract_class(&definition, &decorators),
            _ => None,
        }
    }

    fn extract_function<D: Doc>(
        &self,
        node: &Node<D>,
        decorators: &DecoratorPrefix,
    ) -> Option<Declaration> {
        let name = node.field("name")?;
        if !self.should_include_name(name.text().as_ref()) {
            return None;
        }
        let header = self.definition_header(node);
        Some(Declaration::single(decorators.apply(&header)))
    }

    fn extract_class<D: Doc>(
        &self,
        node: &Node<D>,
        decorators: &DecoratorPrefix,
    ) -> Option<Declaration> {
        let name = node.field("name")?;
        if !self.should_include_name(name.text().as_ref()) {
            return None;
        }
        let header = decorators.apply(&self.definition_header(node));
        let members = match node.field("body") {
            Some(body) => self.extract_declarations_in(&body, DeclarationContext::Class),
            None => Vec::new(),
        };
        Some(Declaration::block(header, members))
    }

    fn definition_header<D: Doc>(&self, node: &Node<D>) -> String {
        let raw = header_before_body(node, self.source);
        raw.trim_end_matches(':').trim_end().to_string()
    }

    fn extract_type_alias<D: Doc>(&self, node: &Node<D>) -> Option<Declaration> {
        let left = node.field("left")?;
        let name = self.type_alias_name(&left)?;
        if !self.should_include_name(name) {
            return None;
        }
        Some(Declaration::single(normalize_declaration(
            node.text().as_ref(),
        )))
    }

    fn type_alias_name<D: Doc>(&self, left_node: &Node<D>) -> Option<&str> {
        match left_node.kind().as_ref() {
            "identifier" => Some(&self.source[left_node.range()]),
            "type" => left_node
                .children()
                .next()
                .and_then(|child| self.type_alias_name(&child)),
            "generic_type" => left_node
                .children()
                .find(|child| child.kind() == "identifier")
                .map(|ident| &self.source[ident.range()]),
            _ => None,
        }
    }

    fn extract_assignment<D: Doc>(
        &self,
        assignment: &Node<D>,
        context: DeclarationContext,
    ) -> Option<Declaration> {
        let left = assignment.field("left")?;
        if left.kind() != "identifier" {
            return None;
        }
        if !self.should_include_name(left.text().as_ref()) {
            return None;
        }
        let Some(type_node) = assignment.field("type") else {
            return (context == DeclarationContext::Class)
                .then(|| Declaration::single(left.text().into_owned()));
        };
        let annotation = normalize_declaration(type_node.text().as_ref());
        if is_type_alias_annotation(&annotation) {
            return Some(Declaration::single(normalize_declaration(
                assignment.text().as_ref(),
            )));
        }
        let header =
            normalize_declaration(&self.source[assignment.range().start..type_node.range().end]);
        Some(Declaration::single(header))
    }
}

fn is_public_name(name: &str) -> bool {
    !name.starts_with('_') || is_dunder_name(name)
}

fn is_dunder_name(name: &str) -> bool {
    name.len() > 4 && name.starts_with("__") && name.ends_with("__")
}

fn is_type_alias_annotation(annotation: &str) -> bool {
    annotation == "TypeAlias" || annotation.ends_with(".TypeAlias")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_scope_extracts_public_and_dunder_declarations_only() {
        let source = r#"
from dataclasses import dataclass
from enum import Enum
from typing import TypeAlias

UserId: TypeAlias = str
type Token[T] = tuple[UserId, T]
type _InternalAlias = int

MAX_RETRIES: int = 3
_SECRET_KEY: str = "hidden"
logger = get_logger(__name__)

class Role(Enum):
    ADMIN = "admin"
    MEMBER = "member"
    _INTERNAL = "internal"

@dataclass
class User:
    id: UserId
    name: str = "anonymous"
    _password_hash: str = ""

    def __init__(self, id: UserId, name: str) -> None:
        self.id = id
        self.name = name

    @property
    def display_name(self) -> str:
        return self.name

    @classmethod
    def from_raw(cls, raw: str) -> "User":
        return cls(id=raw, name=raw)

    def _reset(self) -> None:
        pass

    def __mangled(self) -> None:
        pass

class _InternalCache:
    size: int = 0

async def create_session(
    user_id: UserId,
    ttl_seconds: int = 3600,
) -> str:
    return user_id

def _helper(x: int) -> int:
    return x + 1
"#;

        let declarations = extract(source, OutlineScope::Public);

        assert_eq!(
            declarations,
            vec![
                Declaration::single("UserId: TypeAlias = str"),
                Declaration::single("type Token[T] = tuple[UserId, T]"),
                Declaration::single("MAX_RETRIES: int"),
                Declaration::block(
                    "class Role(Enum)",
                    vec![Declaration::single("ADMIN"), Declaration::single("MEMBER")],
                ),
                Declaration::block(
                    "@dataclass class User",
                    vec![
                        Declaration::single("id: UserId"),
                        Declaration::single("name: str"),
                        Declaration::single("def __init__(self, id: UserId, name: str) -> None"),
                        Declaration::single("@property def display_name(self) -> str"),
                        Declaration::single("@classmethod def from_raw(cls, raw: str) -> \"User\""),
                    ],
                ),
                Declaration::single(
                    "async def create_session(user_id: UserId, ttl_seconds: int = 3600) -> str"
                ),
            ]
        );
    }

    #[test]
    fn all_scope_includes_private_declarations_and_members() {
        let source = r#"
_SECRET_KEY: str = "hidden"

class _Box:
    _value: int = 0
    _cache = {}

    def _reset(self) -> None:
        pass

    def __mangled(self) -> None:
        pass

def _helper(x: int) -> int:
    return x + 1
"#;

        let declarations = extract(source, OutlineScope::All);

        assert_eq!(
            declarations,
            vec![
                Declaration::single("_SECRET_KEY: str"),
                Declaration::block(
                    "class _Box",
                    vec![
                        Declaration::single("_value: int"),
                        Declaration::single("_cache"),
                        Declaration::single("def _reset(self) -> None"),
                        Declaration::single("def __mangled(self) -> None"),
                    ],
                ),
                Declaration::single("def _helper(x: int) -> int"),
            ]
        );
    }

    #[test]
    fn handles_empty_class_generics_and_stubs() {
        let source = r#"
class Empty:
    pass

class Repo[T](Protocol):
    def fetch(self, url: str) -> T: ...

def first[T](items: list[T]) -> T:
    return items[0]
"#;

        let declarations = extract(source, OutlineScope::Public);

        assert_eq!(
            declarations,
            vec![
                Declaration::single("class Empty {}"),
                Declaration::block(
                    "class Repo[T](Protocol)",
                    vec![Declaration::single("def fetch(self, url: str) -> T")],
                ),
                Declaration::single("def first[T](items: list[T]) -> T"),
            ]
        );
    }
}
