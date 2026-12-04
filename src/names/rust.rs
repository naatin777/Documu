use crate::outline::RustItem;
use crate::outline::RustItemKind;
use std::path::Path;

pub(super) fn module_path(file: &Path) -> Vec<String> {
    let components: Vec<_> = file.components().collect();
    let Some(src_index) = components.iter().rposition(|c| c.as_os_str() == "src") else {
        return Vec::new();
    };
    let after_src = &components[src_index + 1..];
    let Some((file_name, dirs)) = after_src.split_last() else {
        return Vec::new();
    };
    let stem = Path::new(file_name.as_os_str())
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut path: Vec<String> = dirs
        .iter()
        .map(|dir| dir.as_os_str().to_string_lossy().into_owned())
        .collect();
    let is_crate_root = path.is_empty() && (stem == "main" || stem == "lib");
    if stem != "mod" && !is_crate_root {
        path.push(stem);
    }
    path
}

pub(super) fn qualified_names(path: &[String], items: &[RustItem]) -> Vec<String> {
    let mut names = Vec::new();
    for item in items {
        if item.test_only {
            continue;
        }
        let mut item_path = path.to_vec();
        item_path.push(item.name.clone());
        match item.kind {
            RustItemKind::Field | RustItemKind::Variant | RustItemKind::Impl => {}
            _ => names.push(item_path.join("::")),
        }
        names.extend(qualified_names(&item_path, &item.members));
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn module_path_comes_from_the_nearest_src_directory() {
        assert_eq!(module_path(&PathBuf::from("src/skills.rs")), vec!["skills"]);
        assert_eq!(
            module_path(&PathBuf::from("src/check/mod.rs")),
            vec!["check"]
        );
        assert_eq!(
            module_path(&PathBuf::from("src/check/schema.rs")),
            vec!["check", "schema"]
        );
        assert_eq!(
            module_path(&PathBuf::from("src/main.rs")),
            Vec::<String>::new()
        );
        assert_eq!(
            module_path(&PathBuf::from("src/lib.rs")),
            Vec::<String>::new()
        );
        assert_eq!(
            module_path(&PathBuf::from("src/check/main.rs")),
            vec!["check", "main"]
        );
        assert_eq!(
            module_path(&PathBuf::from("crates/foo/src/bar.rs")),
            vec!["bar"]
        );
        assert_eq!(
            module_path(&PathBuf::from("build.rs")),
            Vec::<String>::new()
        );
    }
}
