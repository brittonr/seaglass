#![allow(
    dead_code,
    reason = "shared integration-test helpers are imported by multiple test crates that each use a subset"
)]

use seaglass_pipeline::executor::output_path_policy::RelativeOutputPath;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

pub struct RelativeTempDir<'a> {
    pub prefix: &'a str,
    pub context: &'a str,
}

pub struct RelativeFile<'a> {
    pub filename: &'a str,
    pub context: &'a str,
}

pub struct AuthorityText<'a> {
    pub path: &'a str,
    pub context: &'a str,
}

pub fn temp_dir_or_return(request: RelativeTempDir<'_>) -> Option<TempDir> {
    let scratch_root = Path::new("target/tmp");
    let create_result = std::fs::create_dir_all(scratch_root);
    assert!(create_result.is_ok(), "{}", request.context);
    let result = tempfile::Builder::new()
        .prefix(request.prefix)
        .tempdir_in(scratch_root);
    assert!(result.is_ok(), "{}", request.context);
    result.ok()
}

pub fn relative_file_or_return(temp: &TempDir, request: RelativeFile<'_>) -> Option<PathBuf> {
    let path = temp.path().join(request.filename);
    if !path.is_absolute() {
        return Some(path);
    }

    let current_dir_result = std::env::current_dir();
    assert!(current_dir_result.is_ok(), "{}", request.context);
    let Ok(current_dir) = current_dir_result else {
        return None;
    };
    let relative_result = path.strip_prefix(current_dir);
    assert!(relative_result.is_ok(), "{}", request.context);
    relative_result.ok().map(PathBuf::from)
}

pub fn authority_from_path_or_return(path: &Path, context: &str) -> Option<RelativeOutputPath> {
    let current_dir_result = std::env::current_dir();
    assert!(current_dir_result.is_ok(), "{context}");
    let Ok(current_dir) = current_dir_result else {
        return None;
    };
    let relative_result = path.strip_prefix(&current_dir);
    assert!(relative_result.is_ok(), "{context}");
    let Ok(relative_path) = relative_result else {
        return None;
    };
    authority_from_text_or_return(AuthorityText {
        path: &relative_path.to_string_lossy(),
        context,
    })
}

pub fn authority_from_text_or_return(request: AuthorityText<'_>) -> Option<RelativeOutputPath> {
    let result = RelativeOutputPath::new(request.path);
    assert!(result.is_ok(), "{}", request.context);
    result.ok()
}
