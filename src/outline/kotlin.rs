use super::format::normalize_declaration;
use super::{Declaration, OutlineScope};
use ast_grep_core::Node;
use ast_grep_core::source::Doc;
use ast_grep_language::{LanguageExt, SupportLang};

struct KotlinExtractor<'a> {
    source: &'a str,
    scope: OutlineScope,
}

pub(super) fn extract(source: &str, scope: OutlineScope) -> Vec<Declaration> {
    let grep = SupportLang::Kotlin.ast_grep(source);
    let extractor = KotlinExtractor { source, scope };
    extractor.extract_declarations_in(&grep.root())
}

impl KotlinExtractor<'_> {
    fn extract_declarations_in<D: Doc>(&self, parent: &Node<D>) -> Vec<Declaration> {
        let mut declarations = Vec::new();
        for child in parent.children() {
            match child.kind().as_ref() {
                "class_declaration" | "object_declaration" => {
                    if self.should_include(&child) {
                        declarations.push(self.extract_class_or_object(&child));
                    }
                }
                "companion_object" => {
                    if let Some(declaration) = self.extract_companion_object(&child) {
                        declarations.push(declaration);
                    }
                }
                "function_declaration" => {
                    if self.should_include(&child) {
                        declarations.push(self.extract_function(&child));
                    }
                }
                "secondary_constructor" => {
                    if self.should_include(&child) {
                        declarations.push(self.extract_secondary_constructor(&child));
                    }
                }
                "property_declaration" => {
                    if self.should_include(&child) {
                        declarations.push(self.extract_property(&child));
                    }
                }
                "type_alias" => {
                    if self.should_include(&child) {
                        declarations.push(Declaration::new(normalize_declaration(
                            child.text().as_ref(),
                        )));
                    }
                }
                "enum_entry" => {
                    declarations.push(self.extract_enum_entry(&child));
                }
                _ => {}
            }
        }
        declarations
    }

    fn should_include<D: Doc>(&self, node: &Node<D>) -> bool {
        self.scope == OutlineScope::All || !is_private(node)
    }

    fn extract_class_or_object<D: Doc>(&self, node: &Node<D>) -> Declaration {
        let body = node
            .children()
            .find(|child| matches!(child.kind().as_ref(), "class_body" | "enum_class_body"));
        let Some(body) = body else {
            return Declaration::new(normalize_declaration(&self.source[node.range()]));
        };
        let header = normalize_declaration(&self.source[node.range().start..body.range().start]);
        let members = self.extract_declarations_in(&body);
        Declaration::with_members(header, members)
    }

    fn extract_companion_object<D: Doc>(&self, node: &Node<D>) -> Option<Declaration> {
        if !self.should_include(node) {
            return None;
        }
        let Some(body) = node.children().find(|child| child.kind() == "class_body") else {
            return Some(Declaration::new(normalize_declaration(
                &self.source[node.range()],
            )));
        };
        let members = self.extract_declarations_in(&body);
        if members.is_empty() {
            return None;
        }
        let header = normalize_declaration(&self.source[node.range().start..body.range().start]);
        Some(Declaration::with_members(header, members))
    }

    fn extract_function<D: Doc>(&self, node: &Node<D>) -> Declaration {
        let header = match node
            .children()
            .find(|child| child.kind() == "function_body")
        {
            Some(body) => &self.source[node.range().start..body.range().start],
            None => &self.source[node.range()],
        };
        Declaration::new(normalize_declaration(header))
    }

    fn extract_secondary_constructor<D: Doc>(&self, node: &Node<D>) -> Declaration {
        let end = node
            .children()
            .find(|child| {
                matches!(
                    child.kind().as_ref(),
                    "constructor_delegation_call" | "statements" | "{"
                )
            })
            .map(|stop| {
                self.source[node.range().start..stop.range().start]
                    .trim_end()
                    .trim_end_matches(':')
                    .trim_end()
                    .len()
                    + node.range().start
            })
            .unwrap_or_else(|| node.range().end);
        Declaration::new(normalize_declaration(&self.source[node.range().start..end]))
    }

    fn extract_property<D: Doc>(&self, node: &Node<D>) -> Declaration {
        let end = node
            .children()
            .find(|child| {
                matches!(
                    child.kind().as_ref(),
                    "=" | "property_delegate" | "getter" | "setter"
                )
            })
            .map(|stop| stop.range().start)
            .unwrap_or_else(|| node.range().end);
        let text = normalize_declaration(&self.source[node.range().start..end]);
        Declaration::new(text.trim_end_matches(';'))
    }

    fn extract_enum_entry<D: Doc>(&self, node: &Node<D>) -> Declaration {
        let header = match node.children().find(|child| child.kind() == "class_body") {
            Some(body) => &self.source[node.range().start..body.range().start],
            None => &self.source[node.range()],
        };
        Declaration::new(normalize_declaration(header))
    }
}

fn is_private<D: Doc>(node: &Node<D>) -> bool {
    node.children()
        .filter(|child| child.kind() == "modifiers")
        .any(|modifiers| {
            modifiers.children().any(|modifier| {
                modifier.kind() == "visibility_modifier" && modifier.text() == "private"
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_scope_extracts_non_private_declarations_only() {
        let source = r#"
package com.example.auth

typealias UserId = String

const val MAX_RETRIES: Int = 3
private const val SECRET_KEY: String = "hidden"

@JvmInline
value class Token(val raw: String)

enum class Role {
    ADMIN,
    MEMBER,
}

sealed interface AuthResult {
    data class Authenticated(val id: UserId) : AuthResult
    data object Denied : AuthResult
}

class AuthService(
    private val issuer: String,
) {
    val active: Boolean = true
    private val cache: MutableMap<String, Boolean> = mutableMapOf()

    constructor(defaultIssuer: Boolean) : this("documu") {
        val _ = defaultIssuer
    }

    suspend fun login(id: UserId): AuthResult {
        return AuthResult.Authenticated(id)
    }

    fun format(id: UserId): String = "$issuer:$id"

    private fun verify(): Boolean = true

    companion object {
        fun default(): AuthService = AuthService("documu")
        private fun internalFactory(): AuthService = AuthService("internal")
    }
}

object Defaults {
    val timeoutMillis: Long = 5000
}

fun greet(name: String): String = "Hello, $name"

private fun helper(x: Int): Int = x + 1
"#;

        let declarations = extract(source, OutlineScope::Public);

        assert_eq!(
            declarations,
            vec![
                Declaration::new("typealias UserId = String"),
                Declaration::new("const val MAX_RETRIES: Int"),
                Declaration::new("@JvmInline value class Token(val raw: String)"),
                Declaration::with_members(
                    "enum class Role",
                    vec![Declaration::new("ADMIN"), Declaration::new("MEMBER")],
                ),
                Declaration::with_members(
                    "sealed interface AuthResult",
                    vec![
                        Declaration::new("data class Authenticated(val id: UserId) : AuthResult"),
                        Declaration::new("data object Denied : AuthResult"),
                    ],
                ),
                Declaration::with_members(
                    "class AuthService(private val issuer: String)",
                    vec![
                        Declaration::new("val active: Boolean"),
                        Declaration::new("constructor(defaultIssuer: Boolean)"),
                        Declaration::new("suspend fun login(id: UserId): AuthResult"),
                        Declaration::new("fun format(id: UserId): String"),
                        Declaration::with_members(
                            "companion object",
                            vec![Declaration::new("fun default(): AuthService")],
                        ),
                    ],
                ),
                Declaration::with_members(
                    "object Defaults",
                    vec![Declaration::new("val timeoutMillis: Long")],
                ),
                Declaration::new("fun greet(name: String): String"),
            ]
        );
    }

    #[test]
    fn all_scope_includes_private_declarations_and_members() {
        let source = r#"
private class Box {
    private val value: Int = 0
    private fun reset() {}
}

private fun helper(x: Int): Int = x + 1
"#;

        let declarations = extract(source, OutlineScope::All);

        assert_eq!(
            declarations,
            vec![
                Declaration::with_members(
                    "private class Box",
                    vec![
                        Declaration::new("private val value: Int"),
                        Declaration::new("private fun reset()"),
                    ],
                ),
                Declaration::new("private fun helper(x: Int): Int"),
            ]
        );
    }

    #[test]
    fn handles_empty_class_delegated_property_and_generics() {
        let source = r#"
class Empty {}

class Store<T : Any> {
    val label: String by lazy { "store" }
    val count: Int
        get() = 0

    fun <R> map(
        transform: (T) -> R,
    ): List<R> {
        return emptyList()
    }

    companion object : Factory<Store<Any>>
}

fun String.toToken(): String = trim()
internal fun packageCheck(): Boolean = true
"#;

        let declarations = extract(source, OutlineScope::Public);

        assert_eq!(
            declarations,
            vec![
                Declaration::new("class Empty {}"),
                Declaration::with_members(
                    "class Store<T : Any>",
                    vec![
                        Declaration::new("val label: String"),
                        Declaration::new("val count: Int"),
                        Declaration::new("fun <R> map(transform: (T) -> R): List<R>"),
                        Declaration::new("companion object : Factory<Store<Any>>"),
                    ],
                ),
                Declaration::new("fun String.toToken(): String"),
                Declaration::new("internal fun packageCheck(): Boolean"),
            ]
        );
    }
}
