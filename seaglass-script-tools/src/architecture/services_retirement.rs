//! Guard the retired services bucket boundary.

const RETIRED_CRATE_NAME: &str = concat!("seaglass-", "services");
const RETIRED_CRATE_PATH_PREFIX: &str = concat!("seaglass_", "services", "::");
const FIRST_LINE_NUMBER: usize = 1;
const WALK_CAPACITY: usize = 256;
const FINDING_CAPACITY: usize = 8;
const MANIFEST_FILE_NAME: &str = "Cargo.toml";
const RUST_EXTENSION: &str = "rs";
const SOURCE_DIR_NAME: &str = "src";
const SKIP_DIRS: &[&str] = &[
    ".git",
    ".direnv",
    ".cairn",
    "target",
    "node_modules",
    "cairn",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingKind {
    RetiredCrateDirectory,
    ManifestReference,
    ProductionImport,
}

impl FindingKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::RetiredCrateDirectory => "retired-crate-directory",
            Self::ManifestReference => "manifest-reference",
            Self::ProductionImport => "production-import",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub kind: FindingKind,
    pub path: String,
    pub line: Option<usize>,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub findings: Vec<Finding>,
}

impl Report {
    pub fn is_success(&self) -> bool {
        self.findings.is_empty()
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
    #[error("source line number overflowed while scanning {path}")]
    LineNumberOverflow { path: String },
}

pub type Result<T> = std::result::Result<T, Error>;

/// Check that the retired crate directory, manifest references, and production imports are absent.
// r[impl type-relocation.services-bucket-decomposition-completion.scenario.retirement]
// r[impl type-relocation.services-bucket-decomposition-completion.scenario.guard]
pub fn check(repo_root: &std::path::Path) -> Result<Report> {
    assert!(!repo_root.as_os_str().is_empty());
    let mut findings = Vec::with_capacity(FINDING_CAPACITY);
    let retired_dir = repo_root.join(RETIRED_CRATE_NAME);
    if retired_dir.exists() {
        findings.push(Finding {
            kind: FindingKind::RetiredCrateDirectory,
            path: RETIRED_CRATE_NAME.to_string(),
            line: None,
            text: "retired crate directory still exists".to_string(),
        });
    }

    for path in repository_files(repo_root)? {
        let relative = crate::paths::normalize_relative_path(repo_root, &path);
        let content = std::fs::read_to_string(&path).map_err(|source| Error::ReadFile {
            path: path.display().to_string(),
            source,
        })?;
        findings.extend(findings_for_text(&relative, &content)?);
    }
    findings.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then(left.line.cmp(&right.line))
            .then(left.kind.label().cmp(right.kind.label()))
    });

    Ok(Report { findings })
}

fn repository_files(repo_root: &std::path::Path) -> Result<Vec<std::path::PathBuf>> {
    let mut pending = Vec::with_capacity(WALK_CAPACITY);
    let mut files = Vec::with_capacity(WALK_CAPACITY);
    pending.push(repo_root.to_path_buf());

    while let Some(directory) = pending.pop() {
        let entries = std::fs::read_dir(&directory).map_err(|source| Error::ReadDir {
            path: directory.display().to_string(),
            source,
        })?;
        for entry in entries {
            let entry = entry.map_err(|source| Error::ReadDirEntry {
                path: directory.display().to_string(),
                source,
            })?;
            let path = entry.path();
            let file_type = entry.file_type().map_err(|source| Error::ReadDirEntry {
                path: directory.display().to_string(),
                source,
            })?;
            if file_type.is_dir() {
                if !skip_directory(repo_root, &path) {
                    pending.push(path);
                }
            } else if file_type.is_file() && audited_file(&path) {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

fn audited_file(path: &std::path::Path) -> bool {
    if path
        .file_name()
        .is_some_and(|name| name == MANIFEST_FILE_NAME)
    {
        return true;
    }
    path.extension()
        .is_some_and(|extension| extension == RUST_EXTENSION)
        && path
            .components()
            .any(|component| component.as_os_str() == SOURCE_DIR_NAME)
}

fn skip_directory(repo_root: &std::path::Path, path: &std::path::Path) -> bool {
    let relative = crate::paths::normalize_relative_path(repo_root, path);
    SKIP_DIRS
        .iter()
        .any(|skip| relative == *skip || relative.starts_with(&format!("{skip}/")))
}

fn findings_for_text(path: &str, content: &str) -> Result<Vec<Finding>> {
    let is_manifest = path.ends_with(MANIFEST_FILE_NAME);
    let mut findings = Vec::with_capacity(FINDING_CAPACITY);
    for (line_index, line) in content.lines().enumerate() {
        let kind = if is_manifest && line.contains(RETIRED_CRATE_NAME) {
            Some(FindingKind::ManifestReference)
        } else if !is_manifest && line.contains(RETIRED_CRATE_PATH_PREFIX) {
            Some(FindingKind::ProductionImport)
        } else {
            None
        };
        if let Some(kind) = kind {
            let line_number = line_index.checked_add(FIRST_LINE_NUMBER).ok_or_else(|| {
                Error::LineNumberOverflow {
                    path: path.to_string(),
                }
            })?;
            findings.push(Finding {
                kind,
                path: path.to_string(),
                line: Some(line_number),
                text: line.trim().to_string(),
            });
        }
    }
    Ok(findings)
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP_DIR: &str = "app";
    const SOURCE_DIR: &str = "app/src";
    const APP_MANIFEST: &str = "app/Cargo.toml";
    const APP_SOURCE: &str = "app/src/lib.rs";

    fn write_fixture(root: &std::path::Path, path: &str, content: &str) {
        let destination = root.join(path);
        if let Some(parent) = destination.parent() {
            std::fs::create_dir_all(parent).expect("fixture parent should be created");
        }
        std::fs::write(destination, content).expect("fixture file should be written");
    }

    #[test]
    fn accepts_owner_only_workspace() {
        let fixture = tempfile::tempdir().expect("temporary repository should be created");
        write_fixture(
            fixture.path(),
            MANIFEST_FILE_NAME,
            "[workspace]\nmembers = [\"app\"]\n",
        );
        write_fixture(
            fixture.path(),
            APP_MANIFEST,
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\n",
        );
        write_fixture(fixture.path(), APP_SOURCE, "pub fn owner_api() {}\n");
        assert!(fixture.path().join(APP_DIR).is_dir());
        assert!(fixture.path().join(SOURCE_DIR).is_dir());

        let report = check(fixture.path()).expect("owner-only fixture should scan");

        assert!(report.is_success());
    }

    #[test]
    fn rejects_retired_directory_dependency_and_import() {
        let fixture = tempfile::tempdir().expect("temporary repository should be created");
        let retired_name = format!("seaglass-{}", "services");
        let retired_ident = format!("seaglass_{}", "services");
        write_fixture(
            fixture.path(),
            MANIFEST_FILE_NAME,
            &format!("[workspace]\nmembers = [\"{retired_name}\", \"app\"]\n"),
        );
        write_fixture(
            fixture.path(),
            APP_MANIFEST,
            &format!(
                "[package]\nname = \"app\"\nversion = \"0.1.0\"\n[dependencies]\n{retired_name} = {{ path = \"../{retired_name}\" }}\n"
            ),
        );
        write_fixture(
            fixture.path(),
            APP_SOURCE,
            &format!("use {retired_ident}::dataframe;\n"),
        );
        std::fs::create_dir_all(fixture.path().join(&retired_name))
            .expect("retired fixture directory should be created");

        let report = check(fixture.path()).expect("negative fixture should scan");

        assert!(!report.is_success());
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.kind == FindingKind::RetiredCrateDirectory));
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.kind == FindingKind::ManifestReference));
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.kind == FindingKind::ProductionImport));
    }
}
