//! Guard the backend-neutral validation core boundary.

const CORE_DIR: &str = "seaglass-validation-core";
const ADAPTER_DIR: &str = "seaglass-validation-polars";
const MANIFEST: &str = "Cargo.toml";
const SOURCE_DIR: &str = "src";
const FIRST_LINE_NUMBER: usize = 1;
const MANIFEST_FORBIDDEN: &[&str] = &["polars", "seaglass-types", "seaglass-sql"];
const SOURCE_FORBIDDEN: &[&str] = &[
    "polars",
    "DataFrame",
    "Series",
    "DataType",
    "PolarsValidationTable",
    "seaglass_types",
    "seaglass_sql",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub path: String,
    pub line: usize,
    pub token: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub findings: Vec<Finding>,
    pub adapter_exists: bool,
}

impl Report {
    pub fn is_success(&self) -> bool {
        self.adapter_exists && self.findings.is_empty()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not read {path}: {source}")]
    ReadFile {
        path: String,
        source: std::io::Error,
    },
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
    #[error("source line number overflowed for {path}")]
    LineNumberOverflow { path: String },
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn check(repo_root: &std::path::Path) -> Result<Report> {
    let core_root = repo_root.join(CORE_DIR);
    let mut findings = findings_in_file(repo_root, &core_root.join(MANIFEST), MANIFEST_FORBIDDEN)?;
    for source in rust_sources(&core_root.join(SOURCE_DIR))? {
        findings.extend(findings_in_file(repo_root, &source, SOURCE_FORBIDDEN)?);
    }
    findings.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then(left.line.cmp(&right.line))
            .then(left.token.cmp(&right.token))
    });

    Ok(Report {
        findings,
        adapter_exists: repo_root.join(ADAPTER_DIR).join(MANIFEST).is_file(),
    })
}

fn rust_sources(root: &std::path::Path) -> Result<Vec<std::path::PathBuf>> {
    let mut pending = vec![root.to_path_buf()];
    let mut sources = Vec::new();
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
            let file_type = entry.file_type().map_err(|source| Error::ReadDirEntry {
                path: directory.display().to_string(),
                source,
            })?;
            let path = entry.path();
            if file_type.is_dir() {
                pending.push(path);
            } else if file_type.is_file()
                && path.extension().is_some_and(|extension| extension == "rs")
            {
                sources.push(path);
            }
        }
    }
    sources.sort();
    Ok(sources)
}

fn findings_in_file(
    repo_root: &std::path::Path,
    path: &std::path::Path,
    forbidden: &[&str],
) -> Result<Vec<Finding>> {
    let content = std::fs::read_to_string(path).map_err(|source| Error::ReadFile {
        path: path.display().to_string(),
        source,
    })?;
    let relative = crate::paths::normalize_relative_path(repo_root, path);
    let mut findings = Vec::new();
    for (line_index, line) in content.lines().enumerate() {
        for token in forbidden {
            if line.contains(token) {
                let line = line_index.checked_add(FIRST_LINE_NUMBER).ok_or_else(|| {
                    Error::LineNumberOverflow {
                        path: relative.clone(),
                    }
                })?;
                findings.push(Finding {
                    path: relative.clone(),
                    line,
                    token: (*token).to_string(),
                });
            }
        }
    }
    Ok(findings)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_fixture(root: &std::path::Path, path: &str, content: &str) {
        let destination = root.join(path);
        if let Some(parent) = destination.parent() {
            std::fs::create_dir_all(parent).expect("fixture parent must be created");
        }
        std::fs::write(destination, content).expect("fixture must be written");
    }

    #[test]
    fn accepts_backend_neutral_core_with_adapter() {
        let fixture = tempfile::tempdir().expect("fixture directory must be created");
        write_fixture(
            fixture.path(),
            "seaglass-validation-core/Cargo.toml",
            "[package]\nname = \"seaglass-validation-core\"\n",
        );
        write_fixture(
            fixture.path(),
            "seaglass-validation-core/src/lib.rs",
            "pub struct ValidationFacts;\n",
        );
        write_fixture(
            fixture.path(),
            "seaglass-validation-polars/Cargo.toml",
            "[package]\nname = \"seaglass-validation-polars\"\n",
        );

        let report = check(fixture.path()).expect("valid fixture must scan");

        assert!(report.is_success());
    }

    #[test]
    fn rejects_manifest_and_source_backend_leaks() {
        let fixture = tempfile::tempdir().expect("fixture directory must be created");
        write_fixture(
            fixture.path(),
            "seaglass-validation-core/Cargo.toml",
            "[dependencies]\npolars = \"0.53\"\nseaglass-types = { path = \"../seaglass-types\" }\n",
        );
        write_fixture(
            fixture.path(),
            "seaglass-validation-core/src/lib.rs",
            "pub fn validate(frame: &DataFrame) {}\n",
        );
        write_fixture(
            fixture.path(),
            "seaglass-validation-polars/Cargo.toml",
            "[package]\nname = \"seaglass-validation-polars\"\n",
        );

        let report = check(fixture.path()).expect("invalid fixture must scan");

        assert!(!report.is_success());
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.token == "polars"));
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.token == "DataFrame"));
    }
}
