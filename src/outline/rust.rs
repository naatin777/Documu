mod parse;

pub(crate) use parse::{RustItem, RustItemKind, parse};

use super::{Declaration, OutlineScope};

pub(super) fn extract(source: &str, scope: OutlineScope) -> Vec<Declaration> {
    parse(source, scope).iter().map(to_declaration).collect()
}

fn to_declaration(item: &RustItem) -> Declaration {
    let signature = match item.kind {
        RustItemKind::Field | RustItemKind::Variant => format!("{},", item.signature),
        _ => item.signature.clone(),
    };
    let members: Vec<Declaration> = item.members.iter().map(to_declaration).collect();
    if members.is_empty() {
        Declaration::new(signature)
    } else {
        Declaration::with_members(signature, members)
    }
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
