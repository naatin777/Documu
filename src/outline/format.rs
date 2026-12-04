use super::color::{RenderStyle, colorize_file_header, colorize_punctuation, colorize_signature};
use super::{Declaration, FileOutline};

pub fn render_text(outlines: &[FileOutline], style: RenderStyle) -> String {
    let mut output = String::new();
    for (index, outline) in outlines.iter().enumerate() {
        if index > 0 {
            output.push('\n');
        }
        let header = format!("// {}", outline.path.display());
        match style {
            RenderStyle::Plain => output.push_str(&header),
            RenderStyle::Ansi => output.push_str(&colorize_file_header(&header)),
        }
        output.push('\n');
        for declaration in &outline.declarations {
            render_declaration(declaration, 0, style, &mut output);
        }
    }
    output
}

fn render_declaration(
    declaration: &Declaration,
    depth: usize,
    style: RenderStyle,
    output: &mut String,
) {
    let indent = "    ".repeat(depth);
    output.push_str(&indent);
    match style {
        RenderStyle::Plain => output.push_str(declaration.signature.text()),
        RenderStyle::Ansi => output.push_str(&colorize_signature(&declaration.signature)),
    }
    if declaration.members.is_empty() {
        output.push('\n');
        return;
    }
    output.push(' ');
    match style {
        RenderStyle::Plain => output.push('{'),
        RenderStyle::Ansi => output.push_str(&colorize_punctuation("{")),
    }
    output.push('\n');
    for member in &declaration.members {
        render_declaration(member, depth + 1, style, output);
    }
    output.push_str(&indent);
    match style {
        RenderStyle::Plain => output.push('}'),
        RenderStyle::Ansi => output.push_str(&colorize_punctuation("}")),
    }
    output.push('\n');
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
    fn renders_nested_declarations_as_plain_text() {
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
            render_text(&outlines, RenderStyle::Plain),
            "// src/a.rs\npub fn a()\npub enum Status {\n    Active,\n    Idle,\n}\n\n// src/b.rs\npub fn b()\n"
        );
    }

    #[test]
    fn renders_ansi_escape_sequences_when_enabled() {
        let outlines = vec![FileOutline {
            path: PathBuf::from("src/a.rs"),
            declarations: vec![Declaration::single("pub fn greet(name: &str) -> String")],
        }];

        let rendered = render_text(&outlines, RenderStyle::Ansi);

        assert!(rendered.contains("\x1b["));
        assert!(rendered.contains("src/a.rs"));
        assert!(rendered.contains("greet"));
    }
}
