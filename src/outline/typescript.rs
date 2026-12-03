use super::OutlineScope;
use super::format::{format_block, normalize_declaration};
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

pub(super) fn extract(
    source: &str,
    scope: OutlineScope,
    dialect: TypeScriptDialect,
) -> Vec<String> {
    let grep = dialect.support_lang().ast_grep(source);
    extract_declarations_in(&grep.root(), source, scope)
}

fn extract_declarations_in<D: Doc>(
    parent: &Node<D>,
    source: &str,
    scope: OutlineScope,
) -> Vec<String> {
    let mut declarations = Vec::new();
    for child in parent.children() {
        match child.kind().as_ref() {
            "export_statement" => {
                declarations.extend(extract_export(&child, source, scope));
            }
            _ if scope == OutlineScope::All => {
                declarations.extend(extract_declaration(
                    &child,
                    source,
                    scope,
                    ExportModifier::Local,
                ));
            }
            _ => {}
        }
    }
    declarations
}

fn extract_export<D: Doc>(node: &Node<D>, source: &str, scope: OutlineScope) -> Vec<String> {
    let Some(declaration) = node.field("declaration") else {
        let text = normalize_declaration(node.text().as_ref());
        return vec![text.trim_end_matches(';').to_string()];
    };
    let prefix = normalize_declaration(&source[node.range().start..declaration.range().start]);
    extract_declaration(
        &declaration,
        source,
        scope,
        ExportModifier::Exported(&prefix),
    )
}

fn extract_declaration<D: Doc>(
    node: &Node<D>,
    source: &str,
    scope: OutlineScope,
    export: ExportModifier,
) -> Vec<String> {
    match node.kind().as_ref() {
        "function_declaration" | "generator_function_declaration" => {
            vec![export.apply(&format_function(node, source))]
        }
        "function_signature" => {
            let sig = normalize_declaration(node.text().as_ref())
                .trim_end_matches(';')
                .to_string();
            vec![export.apply(&sig)]
        }
        "type_alias_declaration" => {
            let decl = normalize_declaration(node.text().as_ref())
                .trim_end_matches(';')
                .to_string();
            vec![export.apply(&decl)]
        }
        "interface_declaration" => {
            vec![export.apply(&format_interface(node, source))]
        }
        "enum_declaration" => {
            vec![export.apply(&format_enum(node, source))]
        }
        "class_declaration" | "abstract_class_declaration" => {
            vec![export.apply(&format_class(node, source, scope))]
        }
        "lexical_declaration" | "variable_declaration" => {
            extract_variable_declarations(node, source, export)
        }
        "internal_module" | "module" => extract_namespace(node, source, scope, export)
            .into_iter()
            .collect(),
        _ => Vec::new(),
    }
}

fn format_function<D: Doc>(node: &Node<D>, source: &str) -> String {
    let header = match node.field("body") {
        Some(body) => &source[node.range().start..body.range().start],
        None => &source[node.range()],
    };
    normalize_declaration(header)
}

fn format_interface<D: Doc>(node: &Node<D>, source: &str) -> String {
    let Some(body) = node.field("body") else {
        return normalize_declaration(&source[node.range()]);
    };
    let header = normalize_declaration(&source[node.range().start..body.range().start]);
    let members: Vec<String> = body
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
            normalize_declaration(member.text().as_ref())
                .trim_end_matches(';')
                .trim_end_matches(',')
                .to_string()
        })
        .collect();
    format_block(&header, &members)
}

fn format_enum<D: Doc>(node: &Node<D>, source: &str) -> String {
    let Some(body) = node.field("body") else {
        return normalize_declaration(&source[node.range()]);
    };
    let header = normalize_declaration(&source[node.range().start..body.range().start]);
    let members: Vec<String> = body
        .children()
        .filter(|child| {
            matches!(
                child.kind().as_ref(),
                "property_identifier" | "enum_assignment" | "string"
            )
        })
        .map(|member| format!("{},", normalize_declaration(member.text().as_ref())))
        .collect();
    format_block(&header, &members)
}

fn format_class<D: Doc>(node: &Node<D>, source: &str, scope: OutlineScope) -> String {
    let Some(body) = node.field("body") else {
        return normalize_declaration(&source[node.range()]);
    };
    let header = normalize_declaration(&source[node.range().start..body.range().start]);
    let mut members = Vec::new();
    for child in body.children() {
        if scope != OutlineScope::All && is_private_member(&child) {
            continue;
        }
        match child.kind().as_ref() {
            "method_definition" => members.push(format_function(&child, source)),
            "abstract_method_signature" | "method_signature" => {
                members.push(
                    normalize_declaration(child.text().as_ref())
                        .trim_end_matches(';')
                        .to_string(),
                );
            }
            "public_field_definition" => members.push(format_class_field(&child, source)),
            _ => {}
        }
    }
    format_block(&header, &members)
}

fn is_private_member<D: Doc>(member: &Node<D>) -> bool {
    member.children().any(|child| {
        (child.kind() == "accessibility_modifier" && child.text() == "private")
            || child.kind() == "private_property_identifier"
    })
}

fn format_class_field<D: Doc>(node: &Node<D>, source: &str) -> String {
    let end = match node.field("value") {
        Some(value) => {
            source[node.range().start..value.range().start]
                .trim_end()
                .trim_end_matches('=')
                .trim_end()
                .len()
                + node.range().start
        }
        None => node.range().end,
    };
    normalize_declaration(&source[node.range().start..end])
        .trim_end_matches(';')
        .to_string()
}

fn extract_variable_declarations<D: Doc>(
    node: &Node<D>,
    source: &str,
    export: ExportModifier,
) -> Vec<String> {
    let keyword = node
        .children()
        .find_map(|child| VariableKeyword::from_text(child.text().as_ref()))
        .unwrap_or(VariableKeyword::Const);
    let mut declarations = Vec::new();
    for child in node.children() {
        if child.kind() != "variable_declarator" {
            continue;
        }
        if let Some(declaration) = extract_variable_declarator(&child, source, export, keyword) {
            declarations.push(declaration);
        }
    }
    declarations
}

fn extract_variable_declarator<D: Doc>(
    declarator: &Node<D>,
    source: &str,
    export: ExportModifier,
    keyword: VariableKeyword,
) -> Option<String> {
    let name_node = declarator.field("name")?;
    let name_and_type_end = declarator
        .field("type")
        .map(|ty| ty.range().end)
        .unwrap_or_else(|| name_node.range().end);
    let lhs = normalize_declaration(&source[declarator.range().start..name_and_type_end]);
    let body = match declarator.field("value") {
        None => format!("{} {lhs}", keyword.as_str()),
        Some(value) => match value.kind().as_ref() {
            "arrow_function" => {
                let sig = format_arrow_function_signature(&value, source);
                format!("{} {lhs} = {sig}", keyword.as_str())
            }
            "function_expression" => {
                let sig = format_function(&value, source);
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
    Some(export.apply(&body))
}

fn format_arrow_function_signature<D: Doc>(arrow: &Node<D>, source: &str) -> String {
    let header = match arrow.field("body") {
        Some(body) => source[arrow.range().start..body.range().start]
            .trim_end()
            .trim_end_matches("=>")
            .trim_end(),
        None => &source[arrow.range()],
    };
    normalize_declaration(header)
}

fn extract_namespace<D: Doc>(
    node: &Node<D>,
    source: &str,
    scope: OutlineScope,
    export: ExportModifier,
) -> Option<String> {
    let body = node.field("body")?;
    let members = extract_declarations_in(&body, source, scope);
    if members.is_empty() {
        return None;
    }
    let header = normalize_declaration(&source[node.range().start..body.range().start]);
    Some(format_block(&export.apply(&header), &members))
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
                "export type UserId = string & { readonly __brand: \"UserId\" }",
                "export interface UserRepository {\n    findById(id: UserId): Promise<User | null>\n    readonly count: number\n}",
                "export enum Role {\n    Admin = \"admin\",\n    Member = \"member\",\n}",
                "export class AuthService {\n    public readonly issuer: string\n    constructor(private readonly repo: UserRepository)\n    async login(id: UserId): Promise<boolean>\n}",
                "export async function createSession(id: UserId): Promise<string>",
                "export const formatUser = (id: UserId): string",
                "export const MAX_RETRIES: number",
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
                "function helper(x: number): number",
                "class Box {\n    private value: number\n    private reset(): void\n}",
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
                "export interface ButtonProps {\n    label: string\n}",
                "export const Button = ({ label }: ButtonProps): JSX.Element",
            ]
        );
    }
}
