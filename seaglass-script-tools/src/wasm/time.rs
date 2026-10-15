pub const WASM_CRATE_SOURCE_DIRS: &[&str] = &[
    "seaglass-web/src",
    "seaglass-pipeline/src",
    "seaglass-viewmodel/src",
    "seaglass-core/src",
    "seaglass-types/src",
    "seaglass-transformations/src",
    "seaglass-constants/src",
    "seaglass-nickel/src",
    "seaglass-fileio/src",
    "seaglass-sql/src",
    "seaglass-mapping/src",
    "seaglass-validation/src",
    "seaglass-ui/src",
    "docking-layout/src",
    "tiered-cache/src",
];

const DIRECTORY_ENTRY_INITIAL_CAPACITY: usize = 16;
const LINE_NUMBER_BASE: usize = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub path: String,
    pub line_number: usize,
    pub line: String,
    pub reason: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrateReport {
    pub crate_name: String,
    pub source_dir: String,
    pub checked_files: u64,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub crates: Vec<CrateReport>,
}

impl Report {
    pub fn failure_count(&self) -> u64 {
        len_to_count(
            self.crates
                .iter()
                .filter(|crate_report| !crate_report.findings.is_empty())
                .count(),
        )
    }

    pub fn is_success(&self) -> bool {
        self.failure_count() == 0
    }
}

fn len_to_count(len: usize) -> u64 {
    match u64::try_from(len) {
        Ok(value) => value,
        Err(_) => u64::MAX,
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not read directory {path}: {source}")]
    ReadDir {
        path: String,
        source: std::io::Error,
    },
    #[error("could not read directory entry under {path}: {source}")]
    ReadDirEntry {
        path: String,
        source: std::io::Error,
    },
    #[error("could not read {path}: {source}")]
    ReadFile {
        path: String,
        source: std::io::Error,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn check(repo_root: &std::path::Path) -> Result<Report> {
    let mut crates = Vec::with_capacity(WASM_CRATE_SOURCE_DIRS.len());

    for source_dir in WASM_CRATE_SOURCE_DIRS {
        let absolute_source_dir = repo_root.join(source_dir);
        if !absolute_source_dir.is_dir() {
            continue;
        }
        crates.push(check_crate(repo_root, source_dir, &absolute_source_dir)?);
    }

    Ok(Report { crates })
}

fn check_crate(
    repo_root: &std::path::Path,
    source_dir: &str,
    absolute_source_dir: &std::path::Path,
) -> Result<CrateReport> {
    let files = rust_files(absolute_source_dir)?;
    let mut findings = Vec::with_capacity(files.len());

    for file in &files {
        let content = std::fs::read_to_string(file).map_err(|source| Error::ReadFile {
            path: file.display().to_string(),
            source,
        })?;
        let file_findings = findings_for_file(repo_root, file, &content);
        findings.reserve(file_findings.len());
        findings.extend(file_findings);
    }

    Ok(CrateReport {
        crate_name: crate_name(source_dir),
        source_dir: source_dir.to_owned(),
        checked_files: len_to_count(files.len()),
        findings,
    })
}

fn rust_files(root: &std::path::Path) -> Result<Vec<std::path::PathBuf>> {
    debug_assert!(!root.as_os_str().is_empty());
    debug_assert!(root.components().next().is_some());

    let mut pending = Vec::with_capacity(DIRECTORY_ENTRY_INITIAL_CAPACITY);
    let mut files = Vec::with_capacity(DIRECTORY_ENTRY_INITIAL_CAPACITY);
    pending.push(root.to_path_buf());

    while let Some(current) = pending.pop() {
        let partition = read_directory_partition(&current)?;
        pending.reserve(partition.directories.len());
        pending.extend(partition.directories);
        files.reserve(partition.rust_files.len());
        files.extend(partition.rust_files);
    }

    files.sort();
    Ok(files)
}

struct DirectoryPartition {
    directories: Vec<std::path::PathBuf>,
    rust_files: Vec<std::path::PathBuf>,
}

fn read_directory_partition(current: &std::path::Path) -> Result<DirectoryPartition> {
    debug_assert!(!current.as_os_str().is_empty());
    debug_assert!(current.components().next().is_some());

    let entries = std::fs::read_dir(current).map_err(|source| Error::ReadDir {
        path: current.display().to_string(),
        source,
    })?;
    let mut directories = Vec::with_capacity(DIRECTORY_ENTRY_INITIAL_CAPACITY);
    let mut rust_files = Vec::with_capacity(DIRECTORY_ENTRY_INITIAL_CAPACITY);

    for entry in entries {
        let entry = entry.map_err(|source| Error::ReadDirEntry {
            path: current.display().to_string(),
            source,
        })?;
        let path = entry.path();
        let file_type = entry.file_type().map_err(|source| Error::ReadDirEntry {
            path: current.display().to_string(),
            source,
        })?;
        if file_type.is_dir() {
            directories.push(path);
        } else if file_type.is_file() && is_rust_file(&path) {
            rust_files.push(path);
        }
    }

    Ok(DirectoryPartition {
        directories,
        rust_files,
    })
}

fn is_rust_file(path: &std::path::Path) -> bool {
    path.extension().is_some_and(|ext| ext == "rs")
}

fn findings_for_file(
    repo_root: &std::path::Path,
    file: &std::path::Path,
    content: &str,
) -> Vec<Finding> {
    debug_assert!(repo_root.components().next().is_some());
    debug_assert!(!file.as_os_str().is_empty());

    let line_count = content.lines().count();
    let mut findings = Vec::with_capacity(line_count);
    let mut has_previous_cfg_not_wasm = false;
    let relative_path = crate::paths::normalize_relative_path(repo_root, file);

    for (line_index, line) in content.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") {
            has_previous_cfg_not_wasm = false;
            continue;
        }

        if is_native_cfg_line(line) {
            has_previous_cfg_not_wasm = true;
            continue;
        }

        if let Some(reason) = violation_reason(line) {
            if !has_previous_cfg_not_wasm {
                findings.push(Finding {
                    path: relative_path.clone(),
                    line_number: line_index.saturating_add(LINE_NUMBER_BASE),
                    line: line.trim().to_owned(),
                    reason,
                });
            }
            has_previous_cfg_not_wasm = false;
            continue;
        }

        has_previous_cfg_not_wasm = false;
    }

    findings
}

fn violation_reason(line: &str) -> Option<&'static str> {
    if imports_instant_or_system(line) {
        Some("std::time::Instant/SystemTime import is not WASM-safe; use web_time instead")
    } else if calls_now(line) {
        Some("std::time::Instant::now/SystemTime::now is not WASM-safe; use web_time instead")
    } else {
        None
    }
}

fn imports_instant_or_system(line: &str) -> bool {
    let compact: String = line.chars().filter(|ch| !ch.is_whitespace()).collect();
    compact.contains("usestd::time::Instant")
        || compact.contains("usestd::time::SystemTime")
        || compact.contains("usestd::time::{Instant")
        || compact.contains("usestd::time::{SystemTime")
        || compact.contains(",Instant") && compact.contains("usestd::time::{")
        || compact.contains(",SystemTime") && compact.contains("usestd::time::{")
}

fn calls_now(line: &str) -> bool {
    line.contains("std::time::Instant::now") || line.contains("std::time::SystemTime::now")
}

fn is_native_cfg_line(line: &str) -> bool {
    line.contains("cfg(not(target_arch") && line.contains("wasm32")
}

fn crate_name(source_dir: &str) -> String {
    source_dir
        .split('/')
        .next()
        .unwrap_or(source_dir)
        .to_owned()
}

#[cfg(test)]
mod tests;
