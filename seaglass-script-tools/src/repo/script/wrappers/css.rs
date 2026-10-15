use super::*;
use std::io::Read;

pub fn replace_inline_styles_main() -> Result<()> {
    debug_assert!(!inline_style_mappings().is_empty());
    debug_assert!(std::path::Path::new("src").components().next().is_some());

    if self_test("replace-inline-styles") {
        return Ok(());
    }
    let repo = project_root()?;
    let base = repo.join("src");
    let mut total = 0_usize;
    let mut files = 0_usize;
    for file in rust_files(&base)? {
        let count = replace_inline_styles_in_file(&file)?;
        if count > 0 {
            total += count;
            files += 1;
            let rel = file.strip_prefix(&base).unwrap_or(&file);
            println!("Modified {}: {count} replacements", rel.display());
        }
    }
    println!("\nTotal: {total} replacements in {files} files");
    Ok(())
}

const REPO_RUST_FILE_WALK_CAPACITY: usize = 1024;

fn rust_files(dir: &std::path::Path) -> Result<Vec<std::path::PathBuf>> {
    debug_assert!(!dir.as_os_str().is_empty());
    debug_assert!(REPO_RUST_FILE_WALK_CAPACITY > 0);

    let mut files = Vec::with_capacity(REPO_RUST_FILE_WALK_CAPACITY);
    if !dir.exists() {
        return Ok(files);
    }
    let mut pending = Vec::with_capacity(REPO_RUST_FILE_WALK_CAPACITY);
    pending.push(dir.to_path_buf());
    while let Some(current) = pending.pop() {
        for entry in std::fs::read_dir(&current)? {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension() == Some(std::ffi::OsStr::new("rs")) {
                files.push(path);
            }
        }
    }
    Ok(files)
}

pub(super) fn replace_inline_styles_in_file(path: &std::path::Path) -> Result<usize> {
    debug_assert!(!path.as_os_str().is_empty());
    debug_assert!(!inline_style_mappings().is_empty());

    let mut content = String::new();
    std::fs::File::open(path)?.read_to_string(&mut content)?;
    let original = content.clone();
    let mut count = 0_usize;
    for (needle, replacement) in inline_style_mappings() {
        let matches = content.matches(needle).count();
        if matches > 0 {
            content = content.replace(needle, replacement);
            count += matches;
        }
    }
    while let Some(next) = merge_adjacent_class_attrs(&content) {
        content = next;
    }
    if content != original {
        std::fs::write(path, content)?;
    }
    Ok(count)
}

const NEXT_BYTE_OFFSET: usize = 1;

fn merge_adjacent_class_attrs(content: &str) -> Option<String> {
    debug_assert!(content.is_char_boundary(content.len()));
    debug_assert!(NEXT_BYTE_OFFSET > 0);

    let marker = "class: \"";
    let first = content.find(marker)?;
    let after_first = first.checked_add(marker.len())?;
    let first_end = content
        .get(after_first..)?
        .find('"')?
        .checked_add(after_first)?;
    let after_first_end = first_end.checked_add(NEXT_BYTE_OFFSET)?;
    let between = content.get(after_first_end..)?;
    let prefix_len = between.find(marker)?;
    if !between
        .get(..prefix_len)?
        .chars()
        .all(|ch| ch == ',' || ch.is_whitespace())
    {
        return None;
    }
    let second_start = after_first_end
        .checked_add(prefix_len)?
        .checked_add(marker.len())?;
    let second_end = content
        .get(second_start..)?
        .find('"')?
        .checked_add(second_start)?;
    let mut merged = String::new();
    merged.push_str(content.get(..after_first)?);
    merged.push_str(content.get(after_first..first_end)?);
    merged.push(' ');
    merged.push_str(content.get(second_start..second_end)?);
    merged.push_str(content.get(second_end..)?);
    Some(merged)
}

fn inline_style_mappings() -> &'static [(&'static str, &'static str)] {
    &[
        ("style: \"display: flex;\"", "class: \"d-flex\""),
        ("style: \"display: flex\"", "class: \"d-flex\""),
        (
            "style: \"display: flex; flex-direction: column;\"",
            "class: \"d-flex flex-column\"",
        ),
        (
            "style: \"display: flex; align-items: center;\"",
            "class: \"d-flex align-center\"",
        ),
        (
            "style: \"display: flex; justify-content: space-between;\"",
            "class: \"d-flex justify-between\"",
        ),
        ("style: \"padding: 8px;\"", "class: \"p-sm\""),
        ("style: \"padding: 16px;\"", "class: \"p-md\""),
        ("style: \"margin: 0;\"", "class: \"m-0\""),
        ("style: \"gap: 8px;\"", "class: \"gap-sm\""),
        ("style: \"gap: 16px;\"", "class: \"gap-md\""),
        ("style: \"font-weight: bold;\"", "class: \"font-bold\""),
        ("style: \"text-align: center;\"", "class: \"text-center\""),
    ]
}
