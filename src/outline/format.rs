use super::FileOutline;
use crate::error::Result;
use std::io::Write;

pub fn write(outlines: &[FileOutline], writer: &mut impl Write) -> Result<()> {
    for (index, outline) in outlines.iter().enumerate() {
        if index > 0 {
            writeln!(writer)?;
        }
        writeln!(writer, "// {}", outline.path.display())?;
        for declaration in &outline.declarations {
            writeln!(writer, "{declaration}")?;
        }
    }
    Ok(())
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
    fn writes_formatted_outlines() {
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
        let mut output = Vec::new();

        write(&outlines, &mut output).unwrap();

        assert_eq!(
            String::from_utf8(output).unwrap(),
            "// src/a.rs\npub fn a()\n\n// src/b.rs\npub fn b()\n"
        );
    }
}
