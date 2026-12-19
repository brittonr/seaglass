//! Source-level architecture rules that complement the crate dependency guard.
//!
//! Each rule scans git-tracked sources for one shape that a reviewed boundary forbids:
//! parallel pipeline config types, silent parameter parsing, unshared regex compilation,
//! un-pinned Polars edges, kernel dependencies beyond the reviewed set, CSV readers without the
//! encoding prefix check, a drifted receipt schema mirror, raw frames in UI component props,
//! and the table-driven crate boundary guards in `source_rules/boundary_guards.rs`.

const RUST_EXTENSION: &str = ".rs";
const MANIFEST_FILE_NAME: &str = "Cargo.toml";
const FIRST_LINE_NUMBER: usize = 1;
const FINDING_CAPACITY: usize = 16;
/// `architecture/source_rules/` is skipped because its pattern tables spell the forbidden shapes.
const SKIPPED_PREFIXES: &[&str] = &[
    "patches/",
    "target/",
    ".cairn/",
    "evidence/",
    "seaglass-script-tools/src/architecture/source_rules/",
];
const TEST_MODULE_MARKERS: &[&str] = &["#[cfg(test)]", "#[cfg(all(test", "mod tests {"];
const TEST_PATH_MARKERS: &[&str] = &["/tests/", "/benches/", "/examples/"];
const TEST_FILE_SUFFIXES: &[&str] = &["/tests.rs", "_tests.rs"];
const LINE_COMMENT_PREFIX: &str = "//";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rule {
    PipelineConfigRedefinition,
    PipelineConfigConversion,
    SilentParamParse,
    DirectRegexConstruction,
    PolarsDependencyEdge,
    KernelDependency,
    UncheckedCsvReader,
    ReceiptSchemaVersionMirror,
    ComponentFrameProp,
    /// One table-driven boundary guard, labelled by the guard.
    BoundaryGuard(&'static str),
}

impl Rule {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "every rule needs its own report label; a fallback arm would let a new rule ship unlabeled"
        )
    )]
    pub const fn label(self) -> &'static str {
        match self {
            Self::PipelineConfigRedefinition => "pipeline-config-redefinition",
            Self::PipelineConfigConversion => "pipeline-config-conversion",
            Self::SilentParamParse => "silent-param-parse",
            Self::DirectRegexConstruction => "direct-regex-construction",
            Self::PolarsDependencyEdge => "polars-dependency-edge",
            Self::KernelDependency => "kernel-dependency",
            Self::UncheckedCsvReader => "unchecked-csv-reader",
            Self::ReceiptSchemaVersionMirror => "receipt-schema-version-mirror",
            Self::ComponentFrameProp => "component-frame-prop",
            Self::BoundaryGuard(label) => label,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub rule: Rule,
    pub path: String,
    pub line: Option<usize>,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub findings: Vec<Finding>,
    pub scanned_file_count: usize,
}

impl Report {
    pub fn is_success(&self) -> bool {
        self.findings.is_empty()
    }
}

/// One git-tracked Rust source or Cargo manifest, by repo-relative path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceFile {
    pub path: String,
    pub text: String,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    ListFiles(#[from] crate::paths::TrackedFilesError),
    #[error("could not read {path}: {source}")]
    ReadFile {
        path: String,
        source: std::io::Error,
    },
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

pub fn check(repo_root: &std::path::Path) -> Result<Report> {
    let files = load(repo_root)?;
    Ok(evaluate(&files))
}

pub fn load(repo_root: &std::path::Path) -> Result<Vec<SourceFile>> {
    assert!(!repo_root.as_os_str().is_empty());
    let mut files = Vec::with_capacity(FINDING_CAPACITY);
    for path in crate::paths::tracked_files(repo_root)? {
        if !scanned_path(&path) {
            continue;
        }
        let absolute = repo_root.join(&path);
        if !absolute.is_file() {
            continue;
        }
        let text = std::fs::read_to_string(&absolute).map_err(|source| Error::ReadFile {
            path: path.clone(),
            source,
        })?;
        files.push(SourceFile { path, text });
    }
    Ok(files)
}

pub fn evaluate(files: &[SourceFile]) -> Report {
    let mut findings = Vec::with_capacity(FINDING_CAPACITY);
    for file in files {
        findings.extend(config_types::findings(file));
        findings.extend(param_parse::findings(file));
        findings.extend(regex_construction::findings(file));
        findings.extend(polars_manifest::findings(file));
        findings.extend(kernel_manifest::findings(file));
        findings.extend(csv_readers::findings(file));
        findings.extend(component_props::findings(file));
    }
    findings.extend(receipt_version::findings(files));
    findings.extend(boundary_guards::findings(files));
    findings.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then(left.line.cmp(&right.line))
            .then(left.rule.cmp(&right.rule))
    });
    Report {
        findings,
        scanned_file_count: files.len(),
    }
}

pub fn render_finding(finding: &Finding) -> String {
    let line = finding
        .line
        .map(|line| format!(":{line}"))
        .unwrap_or_default();
    format!(
        "{}{} [{}]: {}",
        finding.path,
        line,
        finding.rule.label(),
        finding.text
    )
}

fn scanned_path(path: &str) -> bool {
    let skipped = SKIPPED_PREFIXES
        .iter()
        .any(|prefix| path.starts_with(prefix));
    let relevant = path.ends_with(RUST_EXTENSION) || path.ends_with(MANIFEST_FILE_NAME);
    relevant && !skipped
}

fn is_rust_source(file: &SourceFile) -> bool {
    file.path.ends_with(RUST_EXTENSION)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for the str/slice/iterator operations this helper uses"
    )
)]
fn is_manifest(file: &SourceFile) -> bool {
    file.path == MANIFEST_FILE_NAME || file.path.ends_with("/Cargo.toml")
}

/// True for files that only build into tests, benches, or examples.
fn is_test_path(path: &str) -> bool {
    let rooted = format!("/{path}");
    let in_test_dir = TEST_PATH_MARKERS
        .iter()
        .any(|marker| rooted.contains(marker));
    let test_file = TEST_FILE_SUFFIXES
        .iter()
        .any(|suffix| rooted.ends_with(suffix));
    in_test_dir || test_file
}

/// Production lines of a Rust source with their 1-based line numbers: everything before the
/// first test-module marker, without line comments. Test-only paths yield nothing.
fn production_lines(file: &SourceFile) -> Vec<(usize, &str)> {
    if !is_rust_source(file) || is_test_path(&file.path) {
        return Vec::new();
    }
    let mut lines = Vec::with_capacity(FINDING_CAPACITY);
    for (index, line) in file.text.lines().enumerate() {
        let trimmed = line.trim_start();
        if TEST_MODULE_MARKERS
            .iter()
            .any(|marker| trimmed.starts_with(marker))
        {
            break;
        }
        if trimmed.starts_with(LINE_COMMENT_PREFIX) {
            continue;
        }
        lines.push((line_number(index), line));
    }
    lines
}

/// The production prefix of a Rust source (see [`production_lines`]) as one string.
fn production_text(file: &SourceFile) -> String {
    let lines = production_lines(file);
    let mut text = String::with_capacity(file.text.len());
    for (_, line) in lines {
        text.push_str(line);
        text.push('\n');
    }
    text
}

fn line_number(index: usize) -> usize {
    index.saturating_add(FIRST_LINE_NUMBER)
}

fn compact(text: &str) -> String {
    text.chars().filter(|ch| !ch.is_whitespace()).collect()
}

fn finding(rule: Rule, path: &str, line: Option<usize>, text: impl Into<String>) -> Finding {
    Finding {
        rule,
        path: path.to_string(),
        line,
        text: text.into(),
    }
}

/// Number of table-driven boundary guards evaluated with the other rules.
pub const fn boundary_guard_count() -> usize {
    boundary_guards::GUARDS.len()
}

#[path = "source_rules/boundary_guards.rs"]
mod boundary_guards;
#[path = "source_rules/component_props.rs"]
mod component_props;
#[path = "source_rules/config_types.rs"]
mod config_types;
#[path = "source_rules/csv_readers.rs"]
mod csv_readers;
#[path = "source_rules/kernel_manifest.rs"]
mod kernel_manifest;
#[path = "source_rules/param_parse.rs"]
mod param_parse;
#[path = "source_rules/polars_manifest.rs"]
mod polars_manifest;
#[path = "source_rules/receipt_version.rs"]
mod receipt_version;
#[path = "source_rules/regex_construction.rs"]
mod regex_construction;

#[cfg(test)]
#[path = "source_rules/tests.rs"]
mod tests;
