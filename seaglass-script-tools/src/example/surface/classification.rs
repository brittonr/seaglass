type PathSet = std::collections::BTreeSet<String>;
type DirEntry = std::fs::DirEntry;

const MANIFEST_PATH: &str = "docs/example-surface-classification.ncl";
const EXAMPLES_DIR: &str = "examples";
const README_FILE: &str = "README.md";
const REPO_PATH_SEPARATOR: &str = "/";
const PATH_FIELD: &str = "path";
const CLASS_FIELD: &str = "class";
const OWNER_FIELD: &str = "owner";
const STATUS_FIELD: &str = "status";
const VERIFICATION_FIELD: &str = "verification";
const REASON_FIELD: &str = "reason";
const ENTRY_LINE_PREFIX: &str = "{ path = ";
const TEST_LIKE_PREFIX: &str = "test_";
const FIRST_LINE_NUMBER: usize = 1;
const INITIAL_SURFACE_CAPACITY: usize = 64;

const GETTING_STARTED_CLASS: &str = "getting-started";
const RUNNABLE_PIPELINE_CLASS: &str = "runnable-pipeline";
const COOKBOOK_CLASS: &str = "cookbook";
const PROVIDER_BOUNDARY_CLASS: &str = "provider-boundary";
const CRATE_RUST_EXAMPLE_CLASS: &str = "crate-rust-example";
const LEGACY_INVENTORY_ONLY_CLASS: &str = "legacy-inventory-only";
const EXPECTED_FAILURE_CLASS: &str = "expected-failure";
const GENERATED_ARTIFACT_CLASS: &str = "generated-artifact";
const INTERNAL_TEST_FIXTURE_CLASS: &str = "internal-test-fixture";
const PUBLIC_STATUS: &str = "public";
const INTERNAL_STATUS: &str = "internal";
const DIAGNOSTIC_STATUS: &str = "diagnostic";
const LEGACY_STATUS: &str = "legacy";
const GENERATED_STATUS: &str = "generated";

const REQUIRED_MANIFEST_TOKENS: &[&str] = &[
    "ExampleSurfaceClassificationManifest",
    "ExampleSurfaceEntry",
    "class =",
    "owner =",
    "status =",
    "surfaces =",
];

const ALLOWED_CLASSES: &[&str] = &[
    GETTING_STARTED_CLASS,
    RUNNABLE_PIPELINE_CLASS,
    COOKBOOK_CLASS,
    PROVIDER_BOUNDARY_CLASS,
    CRATE_RUST_EXAMPLE_CLASS,
    LEGACY_INVENTORY_ONLY_CLASS,
    EXPECTED_FAILURE_CLASS,
    GENERATED_ARTIFACT_CLASS,
    INTERNAL_TEST_FIXTURE_CLASS,
];

const ALLOWED_STATUSES: &[&str] = &[
    PUBLIC_STATUS,
    INTERNAL_STATUS,
    DIAGNOSTIC_STATUS,
    LEGACY_STATUS,
    GENERATED_STATUS,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub discovered_surfaces: usize,
    pub manifest_entries: usize,
    pub class_count: usize,
    pub status_count: usize,
    pub public_surfaces: usize,
    pub internal_surfaces: usize,
    pub diagnostic_surfaces: usize,
    pub legacy_surfaces: usize,
    pub generated_surfaces: usize,
    pub test_like_diagnostics: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    path: String,
    class: String,
    owner: String,
    status: String,
    verification: String,
    reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CheckInput {
    discovered_paths: PathSet,
    entries: Vec<Entry>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: &'static str,
        source: std::io::Error,
    },
    #[error("failed to read directory {path}: {source}")]
    ReadDir {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to inspect directory entry {path}: {source}")]
    DirEntry {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("example surface path is not valid UTF-8: {path}")]
    NonUtf8Path { path: std::path::PathBuf },
    #[error("example surface classification manifest missing token: {token}")]
    MissingManifestToken { token: &'static str },
    #[error("example surface classification manifest has no surface entries")]
    EmptyManifest,
    #[error("example surface classification line number overflowed")]
    LineNumberOverflow,
    #[error("example surface classification line {line} field {field} offset overflowed")]
    FieldOffsetOverflow { line: usize, field: &'static str },
    #[error("example surface classification line {line} missing field {field}")]
    MissingField { line: usize, field: &'static str },
    #[error("example surface classification line {line} field {field} is empty")]
    EmptyField { line: usize, field: &'static str },
    #[error("example surface classification manifest contains duplicate path: {path}")]
    DuplicatePath { path: String },
    #[error("example surface classification manifest omits discovered surface: {path}")]
    MissingDiscoveredSurface { path: String },
    #[error("example surface classification manifest references missing surface: {path}")]
    UnknownSurface { path: String },
    #[error("example surface classification manifest uses unknown class {class} for {path}")]
    UnknownClass { path: String, class: String },
    #[error("example surface classification manifest uses unknown status {status} for {path}")]
    UnknownStatus { path: String, status: String },
    #[error(
        "test-like example surface {path} must be diagnostic/internal/expected-failure, not {class}/{status}"
    )]
    PublicTestLikeSurface {
        path: String,
        class: String,
        status: String,
    },
    #[error("example surface classification manifest must include at least one public surface")]
    MissingPublicSurface,
    #[error(
        "example surface classification manifest must include at least one diagnostic test-like surface"
    )]
    MissingDiagnosticTestLikeSurface,
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn run_check(repo_root: &std::path::Path) -> Result<Report> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!MANIFEST_PATH.is_empty());
    debug_assert!(!EXAMPLES_DIR.is_empty());

    let manifest = read_manifest(repo_root)?;
    let entries = manifest_entries(&manifest)?;
    let discovered_paths = discover_surfaces(repo_root)?;
    check(CheckInput {
        discovered_paths,
        entries,
    })
}

fn read_manifest(repo_root: &std::path::Path) -> Result<String> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!REQUIRED_MANIFEST_TOKENS.is_empty());

    let manifest = std::fs::read_to_string(repo_root.join(MANIFEST_PATH)).map_err(|source| {
        Error::ReadFile {
            path: MANIFEST_PATH,
            source,
        }
    })?;
    for token in REQUIRED_MANIFEST_TOKENS {
        if !manifest.contains(token) {
            return Err(Error::MissingManifestToken { token });
        }
    }
    Ok(manifest)
}

fn manifest_entries(manifest: &str) -> Result<Vec<Entry>> {
    debug_assert!(!manifest.is_empty());
    debug_assert!(!ENTRY_LINE_PREFIX.is_empty());

    let mut entries = Vec::with_capacity(manifest.lines().count());
    for (index, line) in manifest.lines().enumerate() {
        let trimmed = line.trim();
        if !trimmed.starts_with(ENTRY_LINE_PREFIX) {
            continue;
        }
        let line_number = index
            .checked_add(FIRST_LINE_NUMBER)
            .ok_or(Error::LineNumberOverflow)?;
        entries.push(entry_line(trimmed, line_number)?);
    }
    if entries.is_empty() {
        return Err(Error::EmptyManifest);
    }
    Ok(entries)
}

fn entry_line(line: &str, line_number: usize) -> Result<Entry> {
    debug_assert!(!line.is_empty());
    debug_assert!(line_number > 0);
    debug_assert!(line.starts_with(ENTRY_LINE_PREFIX));

    Ok(Entry {
        path: required_field(line, line_number, PATH_FIELD)?,
        class: required_field(line, line_number, CLASS_FIELD)?,
        owner: required_field(line, line_number, OWNER_FIELD)?,
        status: required_field(line, line_number, STATUS_FIELD)?,
        verification: required_field(line, line_number, VERIFICATION_FIELD)?,
        reason: required_field(line, line_number, REASON_FIELD)?,
    })
}

fn required_field(line: &str, line_number: usize, field: &'static str) -> Result<String> {
    debug_assert!(!line.is_empty());
    debug_assert!(line_number > 0);
    debug_assert!(!field.is_empty());

    let marker = format!("{field} = \"");
    let marker_start = line.find(&marker).ok_or(Error::MissingField {
        line: line_number,
        field,
    })?;
    let value_start = marker_start
        .checked_add(marker.len())
        .ok_or(Error::FieldOffsetOverflow {
            line: line_number,
            field,
        })?;
    let rest = &line[value_start..];
    let value_end = rest.find('"').ok_or(Error::MissingField {
        line: line_number,
        field,
    })?;
    let value = rest[..value_end].to_string();
    if value.is_empty() {
        return Err(Error::EmptyField {
            line: line_number,
            field,
        });
    }
    Ok(value)
}

fn discover_surfaces(repo_root: &std::path::Path) -> Result<PathSet> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(INITIAL_SURFACE_CAPACITY > 0);

    let examples_dir = repo_root.join(EXAMPLES_DIR);
    let mut entries = Vec::with_capacity(INITIAL_SURFACE_CAPACITY);
    for entry in std::fs::read_dir(&examples_dir).map_err(|source| Error::ReadDir {
        path: examples_dir.clone(),
        source,
    })? {
        entries.push(entry.map_err(|source| Error::DirEntry {
            path: examples_dir.clone(),
            source,
        })?);
    }
    entries.sort_by_key(DirEntry::path);

    let mut discovered = PathSet::new();
    for entry in entries {
        let path = entry.path();
        if should_skip_surface(&path) {
            continue;
        }
        discovered.insert(relative_path(repo_root, &path)?);
    }
    Ok(discovered)
}

fn should_skip_surface(path: &std::path::Path) -> bool {
    path.file_name()
        .and_then(std::ffi::OsStr::to_str)
        .is_some_and(|name| name == README_FILE)
}

fn relative_path(repo_root: &std::path::Path, path: &std::path::Path) -> Result<String> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!path.as_os_str().is_empty());

    let relative = match path.strip_prefix(repo_root) {
        Ok(relative) => relative,
        Err(_) => path,
    };
    let text = relative
        .to_str()
        .ok_or_else(|| Error::NonUtf8Path { path: path.into() })?;
    Ok(text.replace(std::path::MAIN_SEPARATOR, REPO_PATH_SEPARATOR))
}

fn check(input: CheckInput) -> Result<Report> {
    debug_assert!(!ALLOWED_CLASSES.is_empty());
    debug_assert!(!ALLOWED_STATUSES.is_empty());
    debug_assert!(!input.discovered_paths.is_empty());
    debug_assert!(!input.entries.is_empty());

    let mut seen = PathSet::new();
    let mut classes = PathSet::new();
    let mut statuses = PathSet::new();
    let mut public_surfaces = 0_usize;
    let mut internal_surfaces = 0_usize;
    let mut diagnostic_surfaces = 0_usize;
    let mut legacy_surfaces = 0_usize;
    let mut generated_surfaces = 0_usize;
    let mut test_like_diagnostics = 0_usize;

    for entry in &input.entries {
        entry_fields(entry, &input.discovered_paths)?;
        if !seen.insert(entry.path.clone()) {
            return Err(Error::DuplicatePath {
                path: entry.path.clone(),
            });
        }
        classes.insert(entry.class.clone());
        statuses.insert(entry.status.clone());
        match entry.status.as_str() {
            PUBLIC_STATUS => public_surfaces += 1,
            INTERNAL_STATUS => internal_surfaces += 1,
            DIAGNOSTIC_STATUS => diagnostic_surfaces += 1,
            LEGACY_STATUS => legacy_surfaces += 1,
            GENERATED_STATUS => generated_surfaces += 1,
            _ => {}
        }
        if is_test_like(&entry.path) {
            test_like_entry(entry)?;
            test_like_diagnostics += 1;
        }
    }

    require_all_surfaces_declared(&input.discovered_paths, &seen)?;
    if public_surfaces == 0 {
        return Err(Error::MissingPublicSurface);
    }
    if test_like_diagnostics == 0 {
        return Err(Error::MissingDiagnosticTestLikeSurface);
    }

    Ok(Report {
        discovered_surfaces: input.discovered_paths.len(),
        manifest_entries: input.entries.len(),
        class_count: classes.len(),
        status_count: statuses.len(),
        public_surfaces,
        internal_surfaces,
        diagnostic_surfaces,
        legacy_surfaces,
        generated_surfaces,
        test_like_diagnostics,
    })
}

fn require_all_surfaces_declared(discovered_paths: &PathSet, seen: &PathSet) -> Result<()> {
    debug_assert!(!discovered_paths.is_empty());
    debug_assert!(!seen.is_empty());

    for path in discovered_paths {
        if !seen.contains(path) {
            return Err(Error::MissingDiscoveredSurface { path: path.clone() });
        }
    }
    Ok(())
}

fn entry_fields(entry: &Entry, discovered_paths: &PathSet) -> Result<()> {
    debug_assert!(!entry.path.is_empty());
    debug_assert!(!entry.class.is_empty());
    debug_assert!(!entry.owner.is_empty());
    debug_assert!(!entry.status.is_empty());
    debug_assert!(!entry.verification.is_empty());
    debug_assert!(!entry.reason.is_empty());
    debug_assert!(!discovered_paths.is_empty());

    if !discovered_paths.contains(&entry.path) {
        return Err(Error::UnknownSurface {
            path: entry.path.clone(),
        });
    }
    if !ALLOWED_CLASSES.contains(&entry.class.as_str()) {
        return Err(Error::UnknownClass {
            path: entry.path.clone(),
            class: entry.class.clone(),
        });
    }
    if !ALLOWED_STATUSES.contains(&entry.status.as_str()) {
        return Err(Error::UnknownStatus {
            path: entry.path.clone(),
            status: entry.status.clone(),
        });
    }
    Ok(())
}

fn test_like_entry(entry: &Entry) -> Result<()> {
    debug_assert!(!entry.path.is_empty());
    debug_assert!(!entry.class.is_empty());
    debug_assert!(!entry.status.is_empty());

    let class_is_diagnostic =
        entry.class == INTERNAL_TEST_FIXTURE_CLASS || entry.class == EXPECTED_FAILURE_CLASS;
    let status_is_diagnostic = entry.status == INTERNAL_STATUS || entry.status == DIAGNOSTIC_STATUS;
    if class_is_diagnostic && status_is_diagnostic {
        return Ok(());
    }
    Err(Error::PublicTestLikeSurface {
        path: entry.path.clone(),
        class: entry.class.clone(),
        status: entry.status.clone(),
    })
}

fn is_test_like(path: &str) -> bool {
    debug_assert!(!path.is_empty());

    path.rsplit(REPO_PATH_SEPARATOR)
        .next()
        .is_some_and(|name| name.starts_with(TEST_LIKE_PREFIX))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PUBLIC_PATH: &str = "examples/good.ncl";
    const TEST_PATH: &str = "examples/test_diagnostic.ncl";
    const LEGACY_PATH: &str = "examples/legacy.ncl";
    const MISSING_PATH: &str = "examples/missing.ncl";
    const OWNER: &str = "seaglass-cli";
    const VERIFICATION: &str = "scripts/check-example-surface-classification.sh";
    const REASON: &str = "surface is intentionally covered by this test";
    const EXPECTED_ENTRY_COUNT: usize = 3;
    const EXPECTED_CLASS_COUNT: usize = 3;
    const EXPECTED_STATUS_COUNT: usize = 3;

    #[test]
    fn accepts_complete_surface_classification() {
        let discovered_paths = surface_paths(&[PUBLIC_PATH, TEST_PATH, LEGACY_PATH]);
        let entries = complete_entries();

        let report = check(CheckInput {
            discovered_paths,
            entries,
        })
        .expect("complete surface classification should pass");

        assert_eq!(report.discovered_surfaces, report.manifest_entries);
        assert_eq!(report.manifest_entries, EXPECTED_ENTRY_COUNT);
        assert_eq!(report.class_count, EXPECTED_CLASS_COUNT);
        assert_eq!(report.status_count, EXPECTED_STATUS_COUNT);
        assert_eq!(report.public_surfaces, 1);
        assert_eq!(report.diagnostic_surfaces, 1);
        assert_eq!(report.legacy_surfaces, 1);
        assert_eq!(report.test_like_diagnostics, 1);
    }

    #[test]
    fn rejects_missing_owner_field() {
        let manifest = format!(
            r#"
let ExampleSurfaceEntry = {{ path | String, class | String, owner | String, status | String, verification | String, reason | String }} in
let ExampleSurfaceClassificationManifest = {{ surfaces | Array ExampleSurfaceEntry }} in
{{
  surfaces = [
    {{ path = "{PUBLIC_PATH}", class = "{RUNNABLE_PIPELINE_CLASS}", owner = "", status = "{PUBLIC_STATUS}", verification = "{VERIFICATION}", reason = "{REASON}" }},
  ],
}} | ExampleSurfaceClassificationManifest
"#,
        );

        let error = manifest_entries(&manifest).expect_err("empty owner should fail");

        assert!(error.to_string().contains(OWNER_FIELD));
    }

    #[test]
    fn rejects_unknown_class() {
        let discovered_paths = surface_paths(&[PUBLIC_PATH, TEST_PATH, LEGACY_PATH]);
        let entries = vec![
            entry(PUBLIC_PATH, "unknown-class", PUBLIC_STATUS),
            entry(TEST_PATH, INTERNAL_TEST_FIXTURE_CLASS, DIAGNOSTIC_STATUS),
            entry(LEGACY_PATH, LEGACY_INVENTORY_ONLY_CLASS, LEGACY_STATUS),
        ];

        let error = check(CheckInput {
            discovered_paths,
            entries,
        })
        .expect_err("unknown class should fail");

        assert!(error.to_string().contains("unknown class"));
    }

    #[test]
    fn rejects_unknown_status() {
        let discovered_paths = surface_paths(&[PUBLIC_PATH, TEST_PATH, LEGACY_PATH]);
        let entries = vec![
            entry(PUBLIC_PATH, RUNNABLE_PIPELINE_CLASS, "unknown-status"),
            entry(TEST_PATH, INTERNAL_TEST_FIXTURE_CLASS, DIAGNOSTIC_STATUS),
            entry(LEGACY_PATH, LEGACY_INVENTORY_ONLY_CLASS, LEGACY_STATUS),
        ];

        let error = check(CheckInput {
            discovered_paths,
            entries,
        })
        .expect_err("unknown status should fail");

        assert!(error.to_string().contains("unknown status"));
    }

    #[test]
    fn rejects_public_test_like_surface() {
        let discovered_paths = surface_paths(&[PUBLIC_PATH, TEST_PATH, LEGACY_PATH]);
        let entries = vec![
            entry(PUBLIC_PATH, RUNNABLE_PIPELINE_CLASS, PUBLIC_STATUS),
            entry(TEST_PATH, RUNNABLE_PIPELINE_CLASS, PUBLIC_STATUS),
            entry(LEGACY_PATH, LEGACY_INVENTORY_ONLY_CLASS, LEGACY_STATUS),
        ];

        let error = check(CheckInput {
            discovered_paths,
            entries,
        })
        .expect_err("public test-like surface should fail");

        assert!(error.to_string().contains(TEST_PATH));
    }

    #[test]
    fn rejects_manifest_that_omits_discovered_surface() {
        let discovered_paths = surface_paths(&[PUBLIC_PATH, TEST_PATH, LEGACY_PATH]);
        let entries = vec![
            entry(PUBLIC_PATH, RUNNABLE_PIPELINE_CLASS, PUBLIC_STATUS),
            entry(TEST_PATH, INTERNAL_TEST_FIXTURE_CLASS, DIAGNOSTIC_STATUS),
        ];

        let error = check(CheckInput {
            discovered_paths,
            entries,
        })
        .expect_err("missing surface should fail");

        assert!(error.to_string().contains(LEGACY_PATH));
    }

    #[test]
    fn rejects_manifest_that_references_unknown_surface() {
        let discovered_paths = surface_paths(&[PUBLIC_PATH, TEST_PATH, LEGACY_PATH]);
        let mut entries = complete_entries();
        entries.push(entry(MISSING_PATH, RUNNABLE_PIPELINE_CLASS, PUBLIC_STATUS));

        let error = check(CheckInput {
            discovered_paths,
            entries,
        })
        .expect_err("unknown surface should fail");

        assert!(error.to_string().contains(MISSING_PATH));
    }

    #[test]
    fn parses_one_line_surface_entries() {
        let manifest = format!(
            r#"
let ExampleSurfaceEntry = {{ path | String, class | String, owner | String, status | String, verification | String, reason | String }} in
let ExampleSurfaceClassificationManifest = {{ surfaces | Array ExampleSurfaceEntry }} in
{{
  surfaces = [
    {{ path = "{PUBLIC_PATH}", class = "{RUNNABLE_PIPELINE_CLASS}", owner = "{OWNER}", status = "{PUBLIC_STATUS}", verification = "{VERIFICATION}", reason = "{REASON}" }},
  ],
}} | ExampleSurfaceClassificationManifest
"#,
        );

        let entries = manifest_entries(&manifest).expect("entry parses");

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, PUBLIC_PATH);
        assert_eq!(entries[0].class, RUNNABLE_PIPELINE_CLASS);
        assert_eq!(entries[0].owner, OWNER);
    }

    fn complete_entries() -> Vec<Entry> {
        vec![
            entry(PUBLIC_PATH, RUNNABLE_PIPELINE_CLASS, PUBLIC_STATUS),
            entry(TEST_PATH, INTERNAL_TEST_FIXTURE_CLASS, DIAGNOSTIC_STATUS),
            entry(LEGACY_PATH, LEGACY_INVENTORY_ONLY_CLASS, LEGACY_STATUS),
        ]
    }

    fn surface_paths(paths: &[&str]) -> PathSet {
        paths.iter().map(|path| (*path).to_string()).collect()
    }

    fn entry(path: &str, class: &str, status: &str) -> Entry {
        Entry {
            path: path.to_string(),
            class: class.to_string(),
            owner: OWNER.to_string(),
            status: status.to_string(),
            verification: VERIFICATION.to_string(),
            reason: REASON.to_string(),
        }
    }
}
