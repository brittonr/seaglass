const FIRST_LINE_NUMBER: usize = 1;
const AUTHORITY_FINDING_CAPACITY: usize = 32;

const SCOPED_FILES: &[&str] = &[
    "seaglass-pipeline/src/executor/data_format.rs",
    "seaglass-pipeline/src/executor/async_data_loading.rs",
    "seaglass-pipeline/src/executor/transformations/row_ops.rs",
    "seaglass-pipeline/src/lazy_execution/export_operations.rs",
    "seaglass-pipeline/src/streaming/writer.rs",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub path: String,
    pub line_number: usize,
    pub reason: &'static str,
    pub line: String,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("line number overflow while scanning {path}")]
    LineNumberOverflow { path: String },
    #[error("could not read {path}: {source}")]
    ReadFile {
        path: String,
        source: std::io::Error,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub checked_files: usize,
    pub findings: Vec<Finding>,
}

impl Report {
    pub fn is_success(&self) -> bool {
        self.findings.is_empty()
    }
}

pub fn check(repo_root: &std::path::Path) -> Result<Report> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!SCOPED_FILES.is_empty());

    let files = scoped_files(repo_root);
    let mut findings = Vec::with_capacity(AUTHORITY_FINDING_CAPACITY);

    for path in &files {
        let content = std::fs::read_to_string(path).map_err(|source| Error::ReadFile {
            path: path.display().to_string(),
            source,
        })?;
        let relative_path = crate::paths::normalize_relative_path(repo_root, path);
        for (line_index, line) in content.lines().enumerate() {
            if line.contains("TrustedOutputPath") {
                continue;
            }
            let compact_line: String = line.chars().filter(|ch| !ch.is_whitespace()).collect();
            for pattern in patterns() {
                if compact_line.contains(pattern.needle) {
                    let line_number =
                        line_index.checked_add(FIRST_LINE_NUMBER).ok_or_else(|| {
                            Error::LineNumberOverflow {
                                path: relative_path.clone(),
                            }
                        })?;
                    findings.push(Finding {
                        path: relative_path.clone(),
                        line_number,
                        reason: pattern.reason,
                        line: line.trim().to_string(),
                    });
                }
            }
        }
    }

    Ok(Report {
        checked_files: files.len(),
        findings,
    })
}

fn scoped_files(repo_root: &std::path::Path) -> Vec<std::path::PathBuf> {
    SCOPED_FILES
        .iter()
        .map(|relative| repo_root.join(relative))
        .collect()
}

#[derive(Debug, Clone, Copy)]
struct Pattern {
    needle: &'static str,
    reason: &'static str,
}

fn patterns() -> &'static [Pattern] {
    &[
        Pattern {
            needle: "open_default_output_file(Path::new",
            reason: "default output open must receive RelativeOutputPath, not Path::new(raw)",
        },
        Pattern {
            needle: "open_default_output_file(std::path::Path::new",
            reason: "default output open must receive RelativeOutputPath, not Path::new(raw)",
        },
        Pattern {
            needle: "validate_default_output_path(Path::new",
            reason: "default output validation must receive RelativeOutputPath, not Path::new(raw)",
        },
        Pattern {
            needle: "validate_default_output_path(std::path::Path::new",
            reason: "default output validation must receive RelativeOutputPath, not Path::new(raw)",
        },
        Pattern {
            needle: "DataFrameWriteTarget::new(Path::new",
            reason: "DataFrameWriteTarget must be constructed from RelativeOutputPath",
        },
        Pattern {
            needle: "DataFrameWriteTarget::new(std::path::Path::new",
            reason: "DataFrameWriteTarget must be constructed from RelativeOutputPath",
        },
        Pattern {
            needle: "output_path:String",
            reason: "untrusted output_path fields must be RelativeOutputPath",
        },
        Pattern {
            needle: "output_path:&Path",
            reason: "untrusted output_path parameters must not use raw Path references",
        },
        Pattern {
            needle: "output_path:&std::path::Path",
            reason: "untrusted output_path parameters must not use raw Path references",
        },
        Pattern {
            needle: "output_path:&str",
            reason: "untrusted output_path parameters must be RelativeOutputPath",
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed_scope(root: &std::path::Path) {
        for relative in SCOPED_FILES {
            let path = root.join(relative);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).expect("parent dir");
            }
            std::fs::write(path, "fn safe(output_path: RelativeOutputPath) {}\n")
                .expect("write scope");
        }
    }

    #[test]
    fn accepts_relative() {
        let temp = tempfile::tempdir().expect("tempdir");
        seed_scope(temp.path());

        let check_result = check(temp.path()).expect("check_result");

        assert!(check_result.is_success());
        assert_eq!(check_result.checked_files, SCOPED_FILES.len());
    }

    #[test]
    fn reports_raw_regressions() {
        let temp = tempfile::tempdir().expect("tempdir");
        seed_scope(temp.path());
        std::fs::write(
            temp.path().join("seaglass-pipeline/src/executor/data_format.rs"),
            "struct Export { output_path: String }\nfn f() { open_default_output_file(Path::new(raw)); }\n",
        )
        .expect("write violation");

        let check_result = check(temp.path()).expect("check_result");

        assert!(!check_result.is_success());
        assert_eq!(check_result.findings.len(), 2);
        assert!(check_result.findings.iter().any(|finding| {
            finding.reason == "untrusted output_path fields must be RelativeOutputPath"
                && finding.line_number == 1
        }));
        assert!(check_result.findings.iter().any(|finding| {
            finding.reason
                == "default output open must receive RelativeOutputPath, not Path::new(raw)"
                && finding.line_number == 2
        }));
    }

    #[test]
    fn allows_trusted_escape_hatch() {
        let temp = tempfile::tempdir().expect("tempdir");
        seed_scope(temp.path());
        std::fs::write(
            temp.path()
                .join("seaglass-pipeline/src/executor/data_format.rs"),
            "fn safe_output_path(output_path: &Path) { let _trusted = TrustedOutputPath; }\n",
        )
        .expect("write trusted use");

        let check_result = check(temp.path()).expect("check_result");

        assert!(check_result.is_success());
    }
}
