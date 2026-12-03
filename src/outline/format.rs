use super::FileOutline;

pub fn render_text(outlines: &[FileOutline]) -> String {
    let mut output = String::new();
    for (index, outline) in outlines.iter().enumerate() {
        if index > 0 {
            output.push('\n');
        }
        output.push_str(&format!("// {}\n", outline.path.display()));
        for declaration in &outline.declarations {
            output.push_str(declaration);
            output.push('\n');
        }
    }
    output
}

pub(super) fn format_block(header: &str, members: &[String]) -> String {
    if members.is_empty() {
        return format!("{header} {{}}");
    }
    let mut lines = vec![format!("{header} {{")];
    for member in members {
        for line in member.lines() {
            lines.push(format!("    {line}"));
        }
    }
    lines.push("}".to_string());
    lines.join("\n")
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
    fn renders_outlines_as_text() {
        let outlines = vec![
            FileOutline {
                path: PathBuf::from("src/a.rs"),
                declarations: vec!["pub fn a()".to_string()],
            },
            FileOutline {
                path: PathBuf::from("src/b.rs"),
                declarations: vec!["pub fn b()".to_string()],
            },
        ];

        assert_eq!(
            render_text(&outlines),
            "// src/a.rs\npub fn a()\n\n// src/b.rs\npub fn b()\n"
        );
    }
}
