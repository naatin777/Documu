use super::format::normalize_declaration;
use super::{Declaration, OutlineScope, header_before_body};
use ast_grep_core::Node;
use ast_grep_core::source::Doc;
use ast_grep_language::{LanguageExt, SupportLang};

#[derive(Clone, Copy, Eq, PartialEq)]
enum DeclarationContext {
    Standard,
    Protocol,
}

struct SwiftExtractor<'a> {
    source: &'a str,
    scope: OutlineScope,
}

pub(super) fn extract(source: &str, scope: OutlineScope) -> Vec<Declaration> {
    let grep = SupportLang::Swift.ast_grep(source);
    let extractor = SwiftExtractor { source, scope };
    extractor.extract_declarations_in(&grep.root(), DeclarationContext::Standard)
}

impl SwiftExtractor<'_> {
    fn extract_declarations_in<D: Doc>(
        &self,
        parent: &Node<D>,
        context: DeclarationContext,
    ) -> Vec<Declaration> {
        let mut declarations = Vec::new();
        for child in parent.children() {
            match child.kind().as_ref() {
                "class_declaration" => {
                    if let Some(declaration) = self.extract_class_declaration(&child) {
                        declarations.push(declaration);
                    }
                }
                "protocol_declaration" => {
                    if self.should_include(&child, context) {
                        declarations.push(self.extract_protocol(&child));
                    }
                }
                "function_declaration" | "init_declaration" => {
                    if self.should_include(&child, context) {
                        declarations
                            .push(Declaration::single(header_before_body(&child, self.source)));
                    }
                }
                "protocol_function_declaration"
                | "protocol_property_declaration"
                | "associatedtype_declaration" => {
                    declarations.push(Declaration::single(normalize_declaration(
                        child.text().as_ref(),
                    )));
                }
                "property_declaration" => {
                    if self.should_include(&child, context) {
                        declarations.push(self.extract_property(&child));
                    }
                }
                "subscript_declaration" => {
                    if self.should_include(&child, context) {
                        declarations.push(self.extract_subscript(&child, context));
                    }
                }
                "typealias_declaration" => {
                    if self.should_include(&child, context) {
                        declarations.push(Declaration::single(normalize_declaration(
                            child.text().as_ref(),
                        )));
                    }
                }
                "enum_entry" => {
                    declarations.push(Declaration::single(normalize_declaration(
                        child.text().as_ref(),
                    )));
                }
                "macro_declaration" if self.should_include(&child, context) => {
                    declarations.push(self.extract_macro(&child));
                }
                _ => {}
            }
        }
        declarations
    }

    fn should_include<D: Doc>(&self, node: &Node<D>, context: DeclarationContext) -> bool {
        self.scope == OutlineScope::All
            || context == DeclarationContext::Protocol
            || !is_private(node)
    }

    fn extract_class_declaration<D: Doc>(&self, node: &Node<D>) -> Option<Declaration> {
        if !self.should_include(node, DeclarationContext::Standard) {
            return None;
        }
        let is_extension = node
            .field("declaration_kind")
            .is_some_and(|kind| kind.text() == "extension");
        let header = header_before_body(node, self.source);
        let members = match node.field("body") {
            Some(body) => self.extract_declarations_in(&body, DeclarationContext::Standard),
            None => Vec::new(),
        };
        if is_extension && members.is_empty() && !has_inheritance_specifier(node) {
            return None;
        }
        Some(Declaration::block(header, members))
    }

    fn extract_protocol<D: Doc>(&self, node: &Node<D>) -> Declaration {
        let header = header_before_body(node, self.source);
        let members = match node.field("body") {
            Some(body) => self.extract_declarations_in(&body, DeclarationContext::Protocol),
            None => Vec::new(),
        };
        Declaration::block(header, members)
    }

    fn extract_property<D: Doc>(&self, node: &Node<D>) -> Declaration {
        let end = node
            .children()
            .find(|child| {
                matches!(
                    child.kind().as_ref(),
                    "=" | "computed_property" | "willset_didset_block"
                )
            })
            .map(|stop| stop.range().start)
            .or_else(|| {
                node.field("computed_value")
                    .map(|value| value.range().start)
            })
            .unwrap_or_else(|| node.range().end);
        Declaration::single(normalize_declaration(&self.source[node.range().start..end]))
    }

    fn extract_subscript<D: Doc>(
        &self,
        node: &Node<D>,
        context: DeclarationContext,
    ) -> Declaration {
        if context == DeclarationContext::Protocol {
            return Declaration::single(normalize_declaration(node.text().as_ref()));
        }
        let header = match node
            .children()
            .find(|child| child.kind() == "computed_property")
        {
            Some(body) => &self.source[node.range().start..body.range().start],
            None => &self.source[node.range()],
        };
        Declaration::single(normalize_declaration(header))
    }

    fn extract_macro<D: Doc>(&self, node: &Node<D>) -> Declaration {
        let end = node
            .children()
            .find(|child| child.kind() == "=")
            .map(|stop| stop.range().start)
            .or_else(|| node.field("definition").map(|def| def.range().start))
            .unwrap_or_else(|| node.range().end);
        Declaration::single(normalize_declaration(&self.source[node.range().start..end]))
    }
}

fn is_private<D: Doc>(node: &Node<D>) -> bool {
    node.children()
        .filter(|child| child.kind() == "modifiers")
        .any(|modifiers| {
            modifiers.children().any(|modifier| {
                modifier.kind() == "visibility_modifier"
                    && matches!(modifier.text().as_ref(), "private" | "fileprivate")
            })
        })
}

fn has_inheritance_specifier<D: Doc>(node: &Node<D>) -> bool {
    node.children()
        .any(|child| child.kind() == "inheritance_specifier")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_scope_extracts_non_private_declarations_only() {
        let source = r#"
import Foundation

public typealias UserId = String

public protocol AuthRepository: Sendable {
    associatedtype Record
    var isReady: Bool { get }
    subscript(id: UserId) -> Record? { get set }
    func find(by id: UserId) async throws -> Record?
}

public enum AuthResult: Equatable {
    case authenticated(id: UserId)
    case denied(reason: String)
}

public struct User: Sendable {
    public let id: UserId
    public private(set) var count: Int = 0
    private var secret: String = "hidden"

    public var displayName: String {
        return id
    }

    public init(id: UserId) {
        self.id = id
    }

    public subscript(index: Int) -> Character {
        return id[id.startIndex]
    }

    private func verify() -> Bool {
        return true
    }
}

public actor SessionStore {
    public func save(id: UserId) {}
    private func prune() {}
}

extension User: CustomStringConvertible {}

extension User {
    public func summary() -> String { id }
    private func debugDetail() -> String { id }
}

extension User {
    private func internalOnly() {}
}

private extension User {
    func hiddenExtensionMethod() {}
}

public func greet(
    name: String,
    loudly: Bool = false
) -> String {
    return name
}

private func helper() {}
fileprivate func fileHelper() {}
"#;

        let declarations = extract(source, OutlineScope::Public);

        assert_eq!(
            declarations,
            vec![
                Declaration::single("public typealias UserId = String"),
                Declaration::block(
                    "public protocol AuthRepository: Sendable",
                    vec![
                        Declaration::single("associatedtype Record"),
                        Declaration::single("var isReady: Bool { get }"),
                        Declaration::single("subscript(id: UserId) -> Record? { get set }"),
                        Declaration::single("func find(by id: UserId) async throws -> Record?"),
                    ],
                ),
                Declaration::block(
                    "public enum AuthResult: Equatable",
                    vec![
                        Declaration::single("case authenticated(id: UserId)"),
                        Declaration::single("case denied(reason: String)"),
                    ],
                ),
                Declaration::block(
                    "public struct User: Sendable",
                    vec![
                        Declaration::single("public let id: UserId"),
                        Declaration::single("public private(set) var count: Int"),
                        Declaration::single("public var displayName: String"),
                        Declaration::single("public init(id: UserId)"),
                        Declaration::single("public subscript(index: Int) -> Character"),
                    ],
                ),
                Declaration::block(
                    "public actor SessionStore",
                    vec![Declaration::single("public func save(id: UserId)")],
                ),
                Declaration::single("extension User: CustomStringConvertible {}"),
                Declaration::block(
                    "extension User",
                    vec![Declaration::single("public func summary() -> String")],
                ),
                Declaration::single(
                    "public func greet(name: String, loudly: Bool = false) -> String"
                ),
            ]
        );
    }

    #[test]
    fn all_scope_includes_private_and_fileprivate_declarations() {
        let source = r#"
private struct Box {
    private var value: Int = 0 {
        didSet { }
    }
    fileprivate func reset() {}
}

fileprivate func helper(x: Int) -> Int {
    return x + 1
}
"#;

        let declarations = extract(source, OutlineScope::All);

        assert_eq!(
            declarations,
            vec![
                Declaration::block(
                    "private struct Box",
                    vec![
                        Declaration::single("private var value: Int"),
                        Declaration::single("fileprivate func reset()"),
                    ],
                ),
                Declaration::single("fileprivate func helper(x: Int) -> Int"),
            ]
        );
    }

    #[test]
    fn handles_macros_generics_and_empty_class() {
        let source = r#"
@freestanding(expression)
public macro stringify<T>(_ value: T) -> (T, String) = #externalMacro(module: "Macros", type: "Stringify")

final class Empty {}

class Store<T: Hashable> {
    init?() { return nil }
    func get<R>(_ transform: (T) -> R) -> R? { return nil }
}
"#;

        let declarations = extract(source, OutlineScope::Public);

        assert_eq!(
            declarations,
            vec![
                Declaration::single(
                    "@freestanding(expression) public macro stringify<T>(_ value: T) -> (T, String)"
                ),
                Declaration::single("final class Empty {}"),
                Declaration::block(
                    "class Store<T: Hashable>",
                    vec![
                        Declaration::single("init?()"),
                        Declaration::single("func get<R>(_ transform: (T) -> R) -> R?"),
                    ],
                ),
            ]
        );
    }
}
