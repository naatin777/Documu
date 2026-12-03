use super::format::normalize_declaration;
use super::{Declaration, OutlineScope, header_before_body};
use ast_grep_core::Node;
use ast_grep_core::source::Doc;
use ast_grep_language::{LanguageExt, SupportLang};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum TypeScriptDialect {
    TypeScript,
    Tsx,
}

impl TypeScriptDialect {
    fn support_lang(self) -> SupportLang {
        match self {
            Self::TypeScript => SupportLang::TypeScript,
            Self::Tsx => SupportLang::Tsx,
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum ExportModifier<'a> {
    Local,
    Exported(&'a str),
}

impl ExportModifier<'_> {
    fn is_exported(self) -> bool {
        matches!(self, Self::Exported(_))
    }

    fn apply(self, declaration: &str) -> String {
        match self {
            Self::Local => declaration.to_string(),
            Self::Exported(prefix) => format!("{prefix} {declaration}"),
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum VariableKeyword {
    Const,
    Let,
    Var,
}

impl VariableKeyword {
    fn from_text(text: &str) -> Option<Self> {
        match text {
            "const" => Some(Self::Const),
            "let" => Some(Self::Let),
            "var" => Some(Self::Var),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Const => "const",
            Self::Let => "let",
            Self::Var => "var",
        }
    }
}

struct TypeScriptExtractor<'a> {
    source: &'a str,
    scope: OutlineScope,
}

pub(super) fn extract(
    source: &str,
    scope: OutlineScope,
    dialect: TypeScriptDialect,
) -> Vec<Declaration> {
    let grep = dialect.support_lang().ast_grep(source);
    let extractor = TypeScriptExtractor { source, scope };
    extractor.extract_declarations_in(&grep.root())
}

impl TypeScriptExtractor<'_> {
    fn extract_declarations_in<D: Doc>(&self, parent: &Node<D>) -> Vec<Declaration> {
        let mut declarations = Vec::new();
        for child in parent.children() {
            match child.kind().as_ref() {
                "export_statement" => {
                    declarations.extend(self.extract_export(&child));
                }
                _ if self.scope == OutlineScope::All => {
                    declarations.extend(self.extract_declaration(&child, ExportModifier::Local));
                }
                _ => {}
            }
        }
        declarations
    }

    fn extract_export<D: Doc>(&self, node: &Node<D>) -> Vec<Declaration> {
        let Some(declaration) = node.field("declaration") else {
            let text = normalize_declaration(node.text().as_ref());
            return vec![Declaration::single(text.trim_end_matches(';'))];
        };
        let prefix =
            normalize_declaration(&self.source[node.range().start..declaration.range().start]);
        self.extract_declaration(&declaration, ExportModifier::Exported(&prefix))
    }

    fn extract_declaration<D: Doc>(
        &self,
        node: &Node<D>,
        export: ExportModifier,
    ) -> Vec<Declaration> {
        match node.kind().as_ref() {
            "function_declaration" | "generator_function_declaration" => {
                vec![Declaration::single(
                    export.apply(&header_before_body(node, self.source)),
                )]
            }
            "function_signature" | "type_alias_declaration" => {
                let text = normalize_declaration(node.text().as_ref());
                vec![Declaration::single(
                    export.apply(text.trim_end_matches(';')),
                )]
            }
            "interface_declaration" => vec![self.extract_interface(node, export)],
            "enum_declaration" => vec![self.extract_enum(node, export)],
            "class_declaration" | "abstract_class_declaration" => {
                vec![self.extract_class(node, export)]
            }
            "lexical_declaration" | "variable_declaration" => {
                self.extract_variable_declarations(node, export)
            }
            "internal_module" | "module" => {
                self.extract_namespace(node, export).into_iter().collect()
            }
            _ => Vec::new(),
        }
    }

    fn extract_interface<D: Doc>(&self, node: &Node<D>, export: ExportModifier) -> Declaration {
        let Some(body) = node.field("body") else {
            return Declaration::single(
                export.apply(&normalize_declaration(&self.source[node.range()])),
            );
        };
        let header = export.apply(&header_before_body(node, self.source));
        let members = body
            .children()
            .filter(|child| {
                matches!(
                    child.kind().as_ref(),
                    "property_signature"
                        | "method_signature"
                        | "call_signature"
                        | "construct_signature"
                        | "index_signature"
                )
            })
            .map(|member| {
                let text = normalize_declaration(member.text().as_ref());
                Declaration::single(text.trim_end_matches(';').trim_end_matches(','))
            })
            .collect();
        Declaration::block(header, members)
    }

    fn extract_enum<D: Doc>(&self, node: &Node<D>, export: ExportModifier) -> Declaration {
        let Some(body) = node.field("body") else {
            return Declaration::single(
                export.apply(&normalize_declaration(&self.source[node.range()])),
            );
        };
        let header = export.apply(&header_before_body(node, self.source));
        let members = body
            .children()
            .filter(|child| {
                matches!(
                    child.kind().as_ref(),
                    "property_identifier" | "enum_assignment" | "string"
                )
            })
            .map(|member| {
                Declaration::single(format!(
                    "{},",
                    normalize_declaration(member.text().as_ref())
                ))
            })
            .collect();
        Declaration::block(header, members)
    }

    fn extract_class<D: Doc>(&self, node: &Node<D>, export: ExportModifier) -> Declaration {
        let Some(body) = node.field("body") else {
            return Declaration::single(
                export.apply(&normalize_declaration(&self.source[node.range()])),
            );
        };
        let header = export.apply(&header_before_body(node, self.source));
        let mut members = Vec::new();
        for child in body.children() {
            if self.scope != OutlineScope::All && is_private_member(&child) {
                continue;
            }
            match child.kind().as_ref() {
                "method_definition" => {
                    members.push(Declaration::single(header_before_body(&child, self.source)));
                }
                "abstract_method_signature" | "method_signature" => {
                    let text = normalize_declaration(child.text().as_ref());
                    members.push(Declaration::single(text.trim_end_matches(';')));
                }
                "public_field_definition" => {
                    members.push(self.extract_class_field(&child));
                }
                _ => {}
            }
        }
        Declaration::block(header, members)
    }

    fn extract_class_field<D: Doc>(&self, node: &Node<D>) -> Declaration {
        let end = match node.field("value") {
            Some(value) => {
                self.source[node.range().start..value.range().start]
                    .trim_end()
                    .trim_end_matches('=')
                    .trim_end()
                    .len()
                    + node.range().start
            }
            None => node.range().end,
        };
        let text = normalize_declaration(&self.source[node.range().start..end]);
        Declaration::single(text.trim_end_matches(';'))
    }

    fn extract_variable_declarations<D: Doc>(
        &self,
        node: &Node<D>,
        export: ExportModifier,
    ) -> Vec<Declaration> {
        let keyword = node
            .children()
            .find_map(|child| VariableKeyword::from_text(child.text().as_ref()))
            .unwrap_or(VariableKeyword::Const);
        let mut declarations = Vec::new();
        for child in node.children() {
            if child.kind() != "variable_declarator" {
                continue;
            }
            if let Some(declaration) = self.extract_variable_declarator(&child, export, keyword) {
                declarations.push(declaration);
            }
        }
        declarations
    }

    fn extract_variable_declarator<D: Doc>(
        &self,
        declarator: &Node<D>,
        export: ExportModifier,
        keyword: VariableKeyword,
    ) -> Option<Declaration> {
        let name_node = declarator.field("name")?;
        let name_and_type_end = declarator
            .field("type")
            .map(|ty| ty.range().end)
            .unwrap_or_else(|| name_node.range().end);
        let lhs = normalize_declaration(&self.source[declarator.range().start..name_and_type_end]);
        let body = match declarator.field("value") {
            None => format!("{} {lhs}", keyword.as_str()),
            Some(value) => match value.kind().as_ref() {
                "arrow_function" => {
                    let sig = self.format_arrow_function_signature(&value);
                    format!("{} {lhs} = {sig}", keyword.as_str())
                }
                "function_expression" => {
                    let sig = header_before_body(&value, self.source);
                    format!("{} {lhs} = {sig}", keyword.as_str())
                }
                _ => {
                    if export.is_exported() || declarator.field("type").is_some() {
                        format!("{} {lhs}", keyword.as_str())
                    } else {
                        return None;
                    }
                }
            },
        };
        Some(Declaration::single(export.apply(&body)))
    }

    fn format_arrow_function_signature<D: Doc>(&self, arrow: &Node<D>) -> String {
        let header = match arrow.field("body") {
            Some(body) => self.source[arrow.range().start..body.range().start]
                .trim_end()
                .trim_end_matches("=>")
                .trim_end(),
            None => &self.source[arrow.range()],
        };
        normalize_declaration(header)
    }

    fn extract_namespace<D: Doc>(
        &self,
        node: &Node<D>,
        export: ExportModifier,
    ) -> Option<Declaration> {
        let body = node.field("body")?;
        let members = self.extract_declarations_in(&body);
        if members.is_empty() {
            return None;
        }
        let header = export.apply(&header_before_body(node, self.source));
        Some(Declaration::block(header, members))
    }
}

fn is_private_member<D: Doc>(member: &Node<D>) -> bool {
    member.children().any(|child| {
        (child.kind() == "accessibility_modifier" && child.text() == "private")
            || child.kind() == "private_property_identifier"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_exported_types_functions_and_classes() {
        let source = r#"
export type UserId = string & { readonly __brand: "UserId" };

export interface UserRepository {
    findById(id: UserId): Promise<User | null>;
    readonly count: number;
}

export enum Role {
    Admin = "admin",
    Member = "member",
}

export class AuthService {
    public readonly issuer: string = "documu";
    private secret: string = "hidden";
    #token: string = "hidden";

    constructor(private readonly repo: UserRepository) {}

    async login(id: UserId): Promise<boolean> {
        return id.length > 0;
    }

    private verify(): boolean {
        return true;
    }
}

export async function createSession(id: UserId): Promise<string> {
    return id;
}

export const formatUser = (id: UserId): string => {
    return id;
};

export const MAX_RETRIES: number = 3;

function internalHelper(x: number): number {
    return x + 1;
}
"#;

        let declarations = extract(source, OutlineScope::Public, TypeScriptDialect::TypeScript);

        assert_eq!(
            declarations,
            vec![
                Declaration::single(
                    "export type UserId = string & { readonly __brand: \"UserId\" }"
                ),
                Declaration::block(
                    "export interface UserRepository",
                    vec![
                        Declaration::single("findById(id: UserId): Promise<User | null>"),
                        Declaration::single("readonly count: number"),
                    ],
                ),
                Declaration::block(
                    "export enum Role",
                    vec![
                        Declaration::single("Admin = \"admin\","),
                        Declaration::single("Member = \"member\","),
                    ],
                ),
                Declaration::block(
                    "export class AuthService",
                    vec![
                        Declaration::single("public readonly issuer: string"),
                        Declaration::single("constructor(private readonly repo: UserRepository)"),
                        Declaration::single("async login(id: UserId): Promise<boolean>"),
                    ],
                ),
                Declaration::single(
                    "export async function createSession(id: UserId): Promise<string>"
                ),
                Declaration::single("export const formatUser = (id: UserId): string"),
                Declaration::single("export const MAX_RETRIES: number"),
            ]
        );
    }

    #[test]
    fn all_scope_includes_non_exported_and_private_members() {
        let source = r#"
function helper(x: number): number {
    return x + 1;
}

class Box {
    private value: number = 0;
    private reset(): void {}
}
"#;

        let declarations = extract(source, OutlineScope::All, TypeScriptDialect::TypeScript);

        assert_eq!(
            declarations,
            vec![
                Declaration::single("function helper(x: number): number"),
                Declaration::block(
                    "class Box",
                    vec![
                        Declaration::single("private value: number"),
                        Declaration::single("private reset(): void"),
                    ],
                ),
            ]
        );
    }

    #[test]
    fn extracts_tsx_component_signature() {
        let source = r#"
export interface ButtonProps {
    label: string;
}

export const Button = ({ label }: ButtonProps): JSX.Element => {
    return <button>{label}</button>;
};
"#;

        let declarations = extract(source, OutlineScope::Public, TypeScriptDialect::Tsx);

        assert_eq!(
            declarations,
            vec![
                Declaration::block(
                    "export interface ButtonProps",
                    vec![Declaration::single("label: string")],
                ),
                Declaration::single("export const Button = ({ label }: ButtonProps): JSX.Element"),
            ]
        );
    }
}
