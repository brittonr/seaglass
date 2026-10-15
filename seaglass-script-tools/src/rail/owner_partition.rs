pub const SELECTED_FAMILY: &str = "Cairn/OpenSpec";

const LIB_PATH: &str = "seaglass-script-tools/src/lib.rs";
const CAIRN_OMISSION_BIN_PATH: &str =
    "seaglass-script-tools/src/bin/check-cairn-omission-prevention.rs";
const CAIRN_POLICY_BIN_PATH: &str =
    "seaglass-script-tools/src/bin/check-cairn-policy-cli-compatibility.rs";
const CAIRN_SYNC_BIN_PATH: &str =
    "seaglass-script-tools/src/bin/check-cairn-sync-archive-hygiene.rs";
const OPENSPEC_LIFECYCLE_BIN_PATH: &str =
    "seaglass-script-tools/src/bin/check-openspec-lifecycle.rs";
const FINDING_CAPACITY: usize = 16;
const REQUIRED_FILE_CAPACITY: usize = 5;
const REQUIRED_MARKER_CAPACITY: usize = 8;
const REQUIRED_CALLER_CAPACITY: usize = 4;
const FINDING_SEPARATOR: &str = "\n";

const ROOT_MARKERS: &[RequiredMarker] = &[
    RequiredMarker {
        path: LIB_PATH,
        marker: "pub mod cairn {",
        label: "canonical Cairn/OpenSpec owner module root",
    },
    RequiredMarker {
        path: LIB_PATH,
        marker: "pub mod omission {",
        label: "canonical Cairn omission owner module",
    },
    RequiredMarker {
        path: LIB_PATH,
        marker: "pub mod prevention;",
        label: "canonical Cairn omission prevention module",
    },
    RequiredMarker {
        path: LIB_PATH,
        marker: "pub mod policy {",
        label: "canonical Cairn policy owner module",
    },
    RequiredMarker {
        path: LIB_PATH,
        marker: "pub mod sync {",
        label: "canonical Cairn sync/archive owner module",
    },
    RequiredMarker {
        path: LIB_PATH,
        marker: "pub use cairn::omission::prevention as cairn_omission_prevention;",
        label: "Cairn omission compatibility alias",
    },
    RequiredMarker {
        path: LIB_PATH,
        marker: "pub use cairn::policy::cli::compatibility as cairn_policy_cli_compatibility;",
        label: "Cairn policy compatibility alias",
    },
    RequiredMarker {
        path: LIB_PATH,
        marker: "pub use cairn::sync::archive::hygiene as cairn_sync_archive_hygiene;",
        label: "Cairn sync/archive compatibility alias",
    },
];

const CALLERS: &[CallerSpec] = &[
    CallerSpec {
        path: CAIRN_OMISSION_BIN_PATH,
        canonical_marker: "use seaglass_script_tools::cairn::omission::prevention as cairn_omission_prevention;",
        forbidden_marker: Some("seaglass_script_tools::cairn_omission_prevention"),
    },
    CallerSpec {
        path: CAIRN_POLICY_BIN_PATH,
        canonical_marker: "use seaglass_script_tools::cairn::policy::cli::compatibility as cairn_policy_cli_compatibility;",
        forbidden_marker: Some("seaglass_script_tools::cairn_policy_cli_compatibility"),
    },
    CallerSpec {
        path: CAIRN_SYNC_BIN_PATH,
        canonical_marker: "use seaglass_script_tools::cairn::sync::archive::hygiene as cairn_sync_archive_hygiene;",
        forbidden_marker: Some("seaglass_script_tools::cairn_sync_archive_hygiene"),
    },
    CallerSpec {
        path: OPENSPEC_LIFECYCLE_BIN_PATH,
        canonical_marker: "seaglass_script_tools::openspec::lifecycle",
        forbidden_marker: None,
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub path: String,
    pub contents: String,
}

impl SourceFile {
    pub fn new(path: impl Into<String>, contents: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            contents: contents.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub selected_family: &'static str,
    pub files_checked: usize,
    pub compatibility_aliases_checked: usize,
    pub canonical_callers_checked: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub path: String,
    pub problem: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationFailure {
    pub findings: Vec<Finding>,
}

impl std::fmt::Display for ValidationFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let messages = self
            .findings
            .iter()
            .map(|finding| format!("{}: {}", finding.path, finding.problem))
            .collect::<Vec<_>>()
            .join(FINDING_SEPARATOR);
        write!(
            formatter,
            "script-tools rail owner guard failed for {SELECTED_FAMILY}:\n{messages}"
        )
    }
}

impl std::error::Error for ValidationFailure {}

#[derive(Debug, Clone, Copy)]
struct RequiredMarker {
    path: &'static str,
    marker: &'static str,
    label: &'static str,
}

#[derive(Debug, Clone, Copy)]
struct CallerSpec {
    path: &'static str,
    canonical_marker: &'static str,
    forbidden_marker: Option<&'static str>,
}

pub fn required_paths() -> Vec<&'static str> {
    let mut paths = Vec::with_capacity(REQUIRED_FILE_CAPACITY);
    paths.push(LIB_PATH);
    paths.push(CAIRN_OMISSION_BIN_PATH);
    paths.push(CAIRN_POLICY_BIN_PATH);
    paths.push(CAIRN_SYNC_BIN_PATH);
    paths.push(OPENSPEC_LIFECYCLE_BIN_PATH);
    paths
}

pub fn validate_sources(sources: &[SourceFile]) -> Result<Report, ValidationFailure> {
    debug_assert!(ROOT_MARKERS.len() <= REQUIRED_MARKER_CAPACITY);
    debug_assert!(CALLERS.len() <= REQUIRED_CALLER_CAPACITY);

    let mut findings = Vec::with_capacity(FINDING_CAPACITY);
    for path in required_paths() {
        if source_contents(sources, path).is_none() {
            findings.push(Finding {
                path: path.to_string(),
                problem: "required source file was not provided".to_string(),
            });
        }
    }
    check_required_markers(sources, &mut findings);
    check_callers(sources, &mut findings);

    if !findings.is_empty() {
        return Err(ValidationFailure { findings });
    }

    Ok(Report {
        selected_family: SELECTED_FAMILY,
        files_checked: required_paths().len(),
        compatibility_aliases_checked: compatibility_alias_count(),
        canonical_callers_checked: CALLERS.len(),
    })
}

fn check_required_markers(sources: &[SourceFile], findings: &mut Vec<Finding>) {
    debug_assert!(findings.len() <= findings.capacity());

    for marker in ROOT_MARKERS {
        let Some(contents) = source_contents(sources, marker.path) else {
            continue;
        };
        if !contents.contains(marker.marker) {
            findings.push(Finding {
                path: marker.path.to_string(),
                problem: format!("missing {} marker `{}`", marker.label, marker.marker),
            });
        }
    }
}

fn check_callers(sources: &[SourceFile], findings: &mut Vec<Finding>) {
    debug_assert!(findings.len() <= findings.capacity());

    for caller in CALLERS {
        let Some(contents) = source_contents(sources, caller.path) else {
            continue;
        };
        if !contents.contains(caller.canonical_marker) {
            findings.push(Finding {
                path: caller.path.to_string(),
                problem: format!(
                    "missing canonical {SELECTED_FAMILY} owner import `{}`",
                    caller.canonical_marker
                ),
            });
        }
        if caller
            .forbidden_marker
            .is_some_and(|forbidden| contents.contains(forbidden))
        {
            findings.push(Finding {
                path: caller.path.to_string(),
                problem: "caller uses a root compatibility alias instead of the owner boundary"
                    .to_string(),
            });
        }
    }
}

fn source_contents<'a>(sources: &'a [SourceFile], path: &str) -> Option<&'a str> {
    sources
        .iter()
        .find(|source| source.path == path)
        .map(|source| source.contents.as_str())
}

fn compatibility_alias_count() -> usize {
    ROOT_MARKERS
        .iter()
        .filter(|marker| marker.label.contains("compatibility alias"))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXPECTED_COMPATIBILITY_ALIAS_COUNT: usize = 3;
    const EXPECTED_CANONICAL_CALLER_COUNT: usize = 4;
    const EXPECTED_FILE_COUNT: usize = 5;

    #[test]
    fn accepts_cairn_openspec_owner_boundary() {
        let sources = valid_sources();

        let report = validate_sources(&sources).expect("valid owner boundary");

        assert_eq!(report.selected_family, SELECTED_FAMILY);
        assert_eq!(report.files_checked, EXPECTED_FILE_COUNT);
        assert_eq!(
            report.compatibility_aliases_checked,
            EXPECTED_COMPATIBILITY_ALIAS_COUNT
        );
        assert_eq!(
            report.canonical_callers_checked,
            EXPECTED_CANONICAL_CALLER_COUNT
        );
    }

    #[test]
    fn rejects_missing_compatibility_alias() {
        let mut sources = valid_sources();
        remove_marker(
            &mut sources,
            LIB_PATH,
            "pub use cairn::policy::cli::compatibility as cairn_policy_cli_compatibility;",
        );

        let error = validate_sources(&sources).expect_err("missing alias is rejected");

        assert!(error
            .to_string()
            .contains("Cairn policy compatibility alias"));
    }

    #[test]
    fn rejects_caller_using_root_alias() {
        let mut sources = valid_sources();
        replace_contents(
            &mut sources,
            CAIRN_POLICY_BIN_PATH,
            "use seaglass_script_tools::cairn::policy::cli::compatibility as cairn_policy_cli_compatibility;",
            "use seaglass_script_tools::cairn_policy_cli_compatibility;",
        );

        let error = validate_sources(&sources).expect_err("root alias caller is rejected");

        assert!(error
            .to_string()
            .contains("caller uses a root compatibility alias"));
    }

    #[test]
    fn rejects_missing_required_source() {
        let mut sources = valid_sources();
        sources.retain(|source| source.path != CAIRN_SYNC_BIN_PATH);

        let error = validate_sources(&sources).expect_err("missing source is rejected");

        assert!(error
            .to_string()
            .contains("required source file was not provided"));
    }

    fn valid_sources() -> Vec<SourceFile> {
        vec![
            SourceFile::new(
                LIB_PATH,
                "pub mod cairn {\n    pub mod omission {\n        pub mod prevention;\n    }\n    pub mod policy {\n        pub mod cli { pub mod compatibility; }\n    }\n    pub mod sync {\n        pub mod archive { pub mod hygiene; }\n    }\n}\npub use cairn::omission::prevention as cairn_omission_prevention;\npub use cairn::policy::cli::compatibility as cairn_policy_cli_compatibility;\npub use cairn::sync::archive::hygiene as cairn_sync_archive_hygiene;\n",
            ),
            SourceFile::new(
                CAIRN_OMISSION_BIN_PATH,
                "use seaglass_script_tools::cairn::omission::prevention as cairn_omission_prevention;\n",
            ),
            SourceFile::new(
                CAIRN_POLICY_BIN_PATH,
                "use seaglass_script_tools::cairn::policy::cli::compatibility as cairn_policy_cli_compatibility;\n",
            ),
            SourceFile::new(
                CAIRN_SYNC_BIN_PATH,
                "use seaglass_script_tools::cairn::sync::archive::hygiene as cairn_sync_archive_hygiene;\n",
            ),
            SourceFile::new(
                OPENSPEC_LIFECYCLE_BIN_PATH,
                "let options: seaglass_script_tools::openspec::lifecycle::Options;\n",
            ),
        ]
    }

    fn remove_marker(sources: &mut [SourceFile], path: &str, marker: &str) {
        replace_contents(sources, path, marker, "");
    }

    fn replace_contents(sources: &mut [SourceFile], path: &str, old: &str, new: &str) {
        let source = sources
            .iter_mut()
            .find(|source| source.path == path)
            .expect("source exists");
        source.contents = source.contents.replace(old, new);
    }
}
