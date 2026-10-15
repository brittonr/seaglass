#[path = "imports/owners.rs"]
mod owners;

pub const ALLOWLIST_PATH: &str = "docs/nickel-compat-facade-allowlist.txt";
pub(super) const UNKNOWN_OWNER_HINT: &str =
    "unmapped seaglass_nickel facade symbol; add owner before allowlisting";

const ALLOWLIST_FIELD_DELIMITER: char = '\t';
const ALLOWLIST_REQUIRED_FIELDS: usize = 4;
const FIRST_LINE_NUMBER: usize = 1;
const FILE_WALK_CAPACITY: usize = 1024;
const FINDING_CAPACITY: usize = 128;
const FACADE_PREFIX: &str = "seaglass_nickel::";
const RUST_EXTENSION: &str = "rs";

pub(super) const AUDITED_ROOTS: &[&str] = &[
    "seaglass-daemon/src",
    "seaglass-test-harness/src",
    "seaglass-transform-polars/src",
    "seaglass-validation/src",
    "seaglass-validation-io/src",
    "seaglass-web/src",
];

const SKIP_DIRS: &[&str] = &[".git", "target", ".direnv", "node_modules"];

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Finding {
    pub line: usize,
    pub owner: String,
    pub path: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub findings: Vec<Finding>,
    pub unallowed: Vec<Finding>,
}

impl Report {
    pub fn by_file(&self) -> std::collections::BTreeMap<String, Vec<Finding>> {
        let mut grouped: std::collections::BTreeMap<String, Vec<Finding>> =
            std::collections::BTreeMap::new();
        for finding in &self.findings {
            grouped
                .entry(finding.path.clone())
                .or_default()
                .push(finding.clone());
        }
        grouped
    }

    pub fn is_success(&self) -> bool {
        self.unallowed.is_empty()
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
    #[error("line number overflow while scanning {path}")]
    LineNumberOverflow { path: String },
    #[error("could not read {path}: {source}")]
    ReadFile {
        path: String,
        source: std::io::Error,
    },
    #[error("invalid allowlist line {line} in {path}: expected path, text, owner, and gate")]
    InvalidAllowlistLine { line: usize, path: String },
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn check(repo_root: &std::path::Path) -> Result<Report> {
    let findings = scan(repo_root)?;
    let allowed = load_allowlist(repo_root)?;
    let unallowed = findings
        .iter()
        .filter(|finding| !allowed.contains(&finding_key(finding)))
        .cloned()
        .collect();

    Ok(Report {
        findings,
        unallowed,
    })
}

fn scan(repo_root: &std::path::Path) -> Result<Vec<Finding>> {
    let mut findings = Vec::with_capacity(FINDING_CAPACITY);
    for audited_root in AUDITED_ROOTS {
        let root = repo_root.join(audited_root);
        if root.is_dir() {
            for file in rust_files(repo_root, &root)? {
                findings.extend(file_findings(repo_root, &file)?);
            }
        }
    }
    Ok(findings)
}

fn rust_files(
    repo_root: &std::path::Path,
    root: &std::path::Path,
) -> Result<Vec<std::path::PathBuf>> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(FILE_WALK_CAPACITY > 0);

    Walker::new(repo_root, root).finish()
}

struct Walker<'a> {
    repo_root: &'a std::path::Path,
    pending: Vec<std::path::PathBuf>,
    files: Vec<std::path::PathBuf>,
}

impl<'a> Walker<'a> {
    fn new(repo_root: &'a std::path::Path, root: &std::path::Path) -> Self {
        debug_assert!(!repo_root.as_os_str().is_empty());
        debug_assert!(!root.as_os_str().is_empty());

        let mut pending = Vec::with_capacity(FILE_WALK_CAPACITY);
        pending.push(root.to_path_buf());
        Self {
            repo_root,
            pending,
            files: Vec::with_capacity(FILE_WALK_CAPACITY),
        }
    }

    fn finish(mut self) -> Result<Vec<std::path::PathBuf>> {
        debug_assert!(self.pending.len() <= self.pending.capacity());
        debug_assert!(self.files.len() <= self.files.capacity());

        while let Some(current) = self.pending.pop() {
            if is_skipped(self.repo_root, &current) {
                continue;
            }
            self.collect_dir(&current)?;
        }
        self.files.sort();
        Ok(self.files)
    }

    fn collect_dir(&mut self, current: &std::path::Path) -> Result<()> {
        debug_assert!(!current.as_os_str().is_empty());
        debug_assert!(self.files.len() <= self.files.capacity());

        let entries = std::fs::read_dir(current).map_err(|source| Error::ReadDir {
            path: current.display().to_string(),
            source,
        })?;
        for entry in entries {
            let entry = entry.map_err(|source| Error::ReadDirEntry {
                path: current.display().to_string(),
                source,
            })?;
            self.collect_entry(entry, current)?;
        }
        Ok(())
    }

    fn collect_entry(&mut self, entry: std::fs::DirEntry, current: &std::path::Path) -> Result<()> {
        debug_assert!(!current.as_os_str().is_empty());
        debug_assert!(self.pending.len() <= self.pending.capacity());

        let path = entry.path();
        let file_type = entry.file_type().map_err(|source| Error::ReadDirEntry {
            path: current.display().to_string(),
            source,
        })?;
        if file_type.is_dir() {
            self.pending.push(path);
        } else if file_type.is_file() && path.extension().is_some_and(|ext| ext == RUST_EXTENSION) {
            self.files.push(path);
        }
        Ok(())
    }
}

fn file_findings(repo_root: &std::path::Path, file: &std::path::Path) -> Result<Vec<Finding>> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!file.as_os_str().is_empty());

    let content = std::fs::read_to_string(file).map_err(|source| Error::ReadFile {
        path: file.display().to_string(),
        source,
    })?;
    let path = crate::paths::normalize_relative_path(repo_root, file);
    let mut findings = Vec::with_capacity(FINDING_CAPACITY);

    for (line_index, line) in content.lines().enumerate() {
        if is_facade_reference(line) {
            let line_number = source_line_number(&path, line_index)?;
            findings.push(Finding {
                line: line_number,
                owner: owner_hint(line).to_owned(),
                path: path.clone(),
                text: line.trim().to_owned(),
            });
        }
    }

    Ok(findings)
}

fn load_allowlist(repo_root: &std::path::Path) -> Result<std::collections::BTreeSet<String>> {
    let path = repo_root.join(ALLOWLIST_PATH);
    if !path.exists() {
        return Ok(std::collections::BTreeSet::new());
    }
    let content = std::fs::read_to_string(&path).map_err(|source| Error::ReadFile {
        path: path.display().to_string(),
        source,
    })?;
    let mut allowed = std::collections::BTreeSet::new();
    for (line_index, raw_line) in content.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line_number = source_line_number(&path.display().to_string(), line_index)?;
        let fields: Vec<&str> = line.split(ALLOWLIST_FIELD_DELIMITER).collect();
        if fields.len() < ALLOWLIST_REQUIRED_FIELDS
            || fields
                .iter()
                .take(ALLOWLIST_REQUIRED_FIELDS)
                .any(|field| field.trim().is_empty())
        {
            return Err(Error::InvalidAllowlistLine {
                line: line_number,
                path: path.display().to_string(),
            });
        }
        allowed.insert(format!("{}\t{}", fields[0].trim(), fields[1].trim()));
    }
    Ok(allowed)
}

fn finding_key(finding: &Finding) -> String {
    format!("{}\t{}", finding.path, finding.text)
}

fn owner_hint(line: &str) -> &'static str {
    owner_for(line)
        .map(|owner| owner.target)
        .unwrap_or(UNKNOWN_OWNER_HINT)
}

fn owner_for(line: &str) -> Option<&'static owners::Owner> {
    owners::OWNERS.iter().find(|owner| {
        contains_with_boundary(Search {
            line,
            needle: owner.needle,
        })
    })
}

struct Search<'a> {
    line: &'a str,
    needle: &'a str,
}

fn contains_with_boundary(search: Search<'_>) -> bool {
    debug_assert!(!search.needle.is_empty());
    debug_assert!(search.line.is_char_boundary(search.line.len()));

    search.line.match_indices(search.needle).any(|(index, _)| {
        index
            .checked_add(search.needle.len())
            .is_some_and(|byte_index| has_word_boundary_after(search.line, byte_index))
    })
}

fn is_facade_reference(line: &str) -> bool {
    line.contains(FACADE_PREFIX)
}

fn source_line_number(path: &str, line_index: usize) -> Result<usize> {
    line_index
        .checked_add(FIRST_LINE_NUMBER)
        .ok_or_else(|| Error::LineNumberOverflow {
            path: path.to_string(),
        })
}

fn has_word_boundary_after(line: &str, byte_index: usize) -> bool {
    line[byte_index..]
        .chars()
        .next()
        .is_none_or(|next| !next.is_ascii_alphanumeric() && next != '_')
}

fn is_skipped(repo_root: &std::path::Path, path: &std::path::Path) -> bool {
    let relative = crate::paths::normalize_relative_path(repo_root, path);
    SKIP_DIRS
        .iter()
        .any(|skip| relative == *skip || relative.starts_with(&format!("{skip}/")))
}

#[cfg(test)]
#[path = "imports/tests.rs"]
mod tests;
