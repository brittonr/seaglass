//! Guard the backend-neutral viewmodel boundary.

const VIEWMODEL_DIR: &str = "seaglass-viewmodel";
const DATAFRAME_OWNER_DIR: &str = "seaglass-dataframe-model";
const MANIFEST: &str = "Cargo.toml";
const SOURCE_DIR: &str = "src";
const FIRST_LINE_NUMBER: usize = 1;
const TEST_CONFIGURATION: &str = "#[cfg(test)]";
const DIRECT_DEPENDENCY: &str = "polars";
const DIRECT_SOURCE_IDENTIFIERS: &[&str] = &["polars"];
const PURE_BOUNDARY_IDENTIFIERS: &[&str] =
    &["polars", "DataFrame", "Series", "DataType", "PolarsError"];
const PURE_BOUNDARY_FILES: &[&str] = &[
    "seaglass-viewmodel/src/display/export_logic.rs",
    "seaglass-viewmodel/src/display/transformation_validation.rs",
];
const OWNER_EXPORT_MODULE: &str = "pub mod tabular_export;";
const OWNER_EMPTY_CONSTRUCTOR: &str = "pub fn empty_shared_dataframe";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub path: String,
    pub line: usize,
    pub token: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub findings: Vec<Finding>,
    pub missing_owner_exports: Vec<String>,
}

impl Report {
    pub fn is_success(&self) -> bool {
        self.findings.is_empty() && self.missing_owner_exports.is_empty()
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
    let viewmodel_root = repo_root.join(VIEWMODEL_DIR);
    let manifest_path = viewmodel_root.join(MANIFEST);
    let mut findings = manifest_findings(repo_root, &manifest_path)?;
    for source in rust_sources(&viewmodel_root.join(SOURCE_DIR))? {
        findings.extend(production_source_findings(repo_root, &source)?);
    }
    findings.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then(left.line.cmp(&right.line))
            .then(left.token.cmp(&right.token))
    });

    Ok(Report {
        findings,
        missing_owner_exports: missing_owner_exports(repo_root)?,
    })
}

fn manifest_findings(repo_root: &std::path::Path, path: &std::path::Path) -> Result<Vec<Finding>> {
    let content = read_file(path)?;
    let relative = crate::paths::normalize_relative_path(repo_root, path);
    let mut in_normal_dependencies = false;
    let mut findings = Vec::new();

    for (line_index, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_normal_dependencies = is_normal_dependency_section(trimmed);
            continue;
        }
        if !in_normal_dependencies || trimmed.starts_with('#') {
            continue;
        }
        let Some((dependency, _)) = trimmed.split_once('=') else {
            continue;
        };
        if dependency.trim() == DIRECT_DEPENDENCY {
            findings.push(Finding {
                path: relative.clone(),
                line: line_number(line_index, &relative)?,
                token: DIRECT_DEPENDENCY.to_string(),
            });
        }
    }

    Ok(findings)
}

fn is_normal_dependency_section(section: &str) -> bool {
    section == "[dependencies]"
        || (section.starts_with("[target.")
            && section.ends_with(".dependencies]")
            && !section.contains("dev-dependencies")
            && !section.contains("build-dependencies"))
}

fn production_source_findings(
    repo_root: &std::path::Path,
    path: &std::path::Path,
) -> Result<Vec<Finding>> {
    let content = read_file(path)?;
    let relative = crate::paths::normalize_relative_path(repo_root, path);
    let mut findings = Vec::new();
    let forbidden = if PURE_BOUNDARY_FILES.contains(&relative.as_str()) {
        PURE_BOUNDARY_IDENTIFIERS
    } else {
        DIRECT_SOURCE_IDENTIFIERS
    };

    for (line_index, line) in content.lines().enumerate() {
        if line.trim() == TEST_CONFIGURATION {
            break;
        }
        let code = line.split_once("//").map_or(line, |(code, _)| code);
        for token in forbidden {
            if contains_identifier(code, token) {
                findings.push(Finding {
                    path: relative.clone(),
                    line: line_number(line_index, &relative)?,
                    token: (*token).to_string(),
                });
            }
        }
    }

    Ok(findings)
}

fn contains_identifier(line: &str, identifier: &str) -> bool {
    line.match_indices(identifier).any(|(start, _)| {
        let end = start.saturating_add(identifier.len());
        let left_is_identifier = line[..start]
            .chars()
            .next_back()
            .is_some_and(is_identifier_character);
        let right_is_identifier = line[end..]
            .chars()
            .next()
            .is_some_and(is_identifier_character);
        !left_is_identifier && !right_is_identifier
    })
}

fn is_identifier_character(character: char) -> bool {
    character == '_' || character.is_ascii_alphanumeric()
}

fn missing_owner_exports(repo_root: &std::path::Path) -> Result<Vec<String>> {
    let owner_root = repo_root.join(DATAFRAME_OWNER_DIR);
    let lib_path = owner_root.join(SOURCE_DIR).join("lib.rs");
    let shared_path = owner_root.join(SOURCE_DIR).join("shared").join("df.rs");
    let lib = read_file(&lib_path)?;
    let shared = read_file(&shared_path)?;
    let mut missing = Vec::new();
    if !lib.contains(OWNER_EXPORT_MODULE) {
        missing.push(OWNER_EXPORT_MODULE.to_string());
    }
    if !shared.contains(OWNER_EMPTY_CONSTRUCTOR) {
        missing.push(OWNER_EMPTY_CONSTRUCTOR.to_string());
    }
    Ok(missing)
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

fn read_file(path: &std::path::Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|source| Error::ReadFile {
        path: path.display().to_string(),
        source,
    })
}

fn line_number(line_index: usize, path: &str) -> Result<usize> {
    line_index
        .checked_add(FIRST_LINE_NUMBER)
        .ok_or_else(|| Error::LineNumberOverflow {
            path: path.to_string(),
        })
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

    fn write_owner_fixture(root: &std::path::Path) {
        write_fixture(
            root,
            "seaglass-dataframe-model/src/lib.rs",
            "pub mod tabular_export;\n",
        );
        write_fixture(
            root,
            "seaglass-dataframe-model/src/shared/df.rs",
            "pub fn empty_shared_dataframe() {}\n",
        );
    }

    #[test]
    fn accepts_backend_neutral_production_with_test_only_polars() {
        let fixture = tempfile::tempdir().expect("fixture directory must be created");
        write_fixture(
            fixture.path(),
            "seaglass-viewmodel/Cargo.toml",
            "[dependencies]\nserde = \"1\"\n[dev-dependencies]\npolars = \"0.53\"\n",
        );
        write_fixture(
            fixture.path(),
            "seaglass-viewmodel/src/lib.rs",
            "pub struct ExportFacts;\n#[cfg(test)]\nmod tests { use polars::df; }\n",
        );
        write_owner_fixture(fixture.path());

        let report = check(fixture.path()).expect("valid fixture must scan");

        assert!(report.is_success());
    }

    #[test]
    fn rejects_normal_dependency_and_production_vendor_types() {
        let fixture = tempfile::tempdir().expect("fixture directory must be created");
        write_fixture(
            fixture.path(),
            "seaglass-viewmodel/Cargo.toml",
            "[dependencies]\npolars = \"0.53\"\n",
        );
        write_fixture(
            fixture.path(),
            "seaglass-viewmodel/src/display/export_logic.rs",
            "use polars::prelude::DataFrame;\npub fn export(frame: &DataFrame) {}\n",
        );
        write_owner_fixture(fixture.path());

        let report = check(fixture.path()).expect("invalid fixture must scan");

        assert!(!report.is_success());
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.path.ends_with("Cargo.toml") && finding.token == "polars"));
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.token == "DataFrame"));
    }

    #[test]
    fn rejects_missing_dataframe_owner_exports() {
        const EXPECTED_MISSING_EXPORTS: usize = 2;

        let fixture = tempfile::tempdir().expect("fixture directory must be created");
        write_fixture(
            fixture.path(),
            "seaglass-viewmodel/Cargo.toml",
            "[dependencies]\nserde = \"1\"\n",
        );
        write_fixture(
            fixture.path(),
            "seaglass-viewmodel/src/lib.rs",
            "pub struct ExportFacts;\n",
        );
        write_fixture(
            fixture.path(),
            "seaglass-dataframe-model/src/lib.rs",
            "pub struct MissingExports;\n",
        );
        write_fixture(
            fixture.path(),
            "seaglass-dataframe-model/src/shared/df.rs",
            "pub struct MissingConstructor;\n",
        );

        let report = check(fixture.path()).expect("invalid owner fixture must scan");

        assert!(!report.is_success());
        assert_eq!(report.missing_owner_exports.len(), EXPECTED_MISSING_EXPORTS);
    }
}
