use super::{Declaration, FileOutline};

pub fn render_text(outlines: &[FileOutline]) -> String {
    let mut output = String::new();
    for (index, outline) in outlines.iter().enumerate() {
        if index > 0 {
            output.push('\n');
        }
        output.push_str(&format!("// {}\n", outline.path.display()));
        for declaration in &outline.declarations {
            render_declaration(declaration, 0, &mut output);
        }
    }
    output
}

fn render_declaration(declaration: &Declaration, depth: usize, output: &mut String) {
    let indent = "    ".repeat(depth);
    if declaration.members.is_empty() {
        output.push_str(&indent);
        output.push_str(&declaration.signature);
        output.push('\n');
        return;
    }
    output.push_str(&indent);
    output.push_str(&declaration.signature);
    output.push_str(" {\n");
    for member in &declaration.members {
        render_declaration(member, depth + 1, output);
    }
    output.push_str(&indent);
    output.push_str("}\n");
}

pub(super) fn normalize_declaration(text: &str) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed
        .replace("( ", "(")
        .replace(" )", ")")
        .replace(",)", ")")
        .replace(", }", " }")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn renders_nested_declarations_as_text() {
        let outlines = vec![
            FileOutline {
                path: PathBuf::from("src/a.rs"),
                declarations: vec![
                    Declaration::single("pub fn a()"),
                    Declaration::block(
                        "pub enum Status",
                        vec![Declaration::single("Active,"), Declaration::single("Idle,")],
                    ),
                ],
            },
            FileOutline {
                path: PathBuf::from("src/b.rs"),
                declarations: vec![Declaration::single("pub fn b()")],
            },
        ];

        assert_eq!(
            render_text(&outlines),
            "// src/a.rs\npub fn a()\npub enum Status {\n    Active,\n    Idle,\n}\n\n// src/b.rs\npub fn b()\n"
        );
    }
}
