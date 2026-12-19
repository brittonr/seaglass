const ACTIVE_CHANGES_DIR: &str = ".cairn/changes";
const ARCHIVE_DIR: &str = ".cairn/archive";
const ACCEPTED_SPECS_DIR: &str = ".cairn/specs";
const SPEC_FILE_NAME: &str = "spec.md";
const SPECS_DIR_NAME: &str = "specs";
const TASKS_FILE_NAME: &str = "tasks.md";
const ACTIVE_CHANGE_REFERENCE: &str = ".cairn/changes/";
const FIRST_LINE_NUMBER: usize = 1;
const SUCCESS_MESSAGE: &str = "cairn sync/archive hygiene ok: archives and specs are clean";
const EPOCH_ARCHIVE_PREFIX: &str = "1970-01-01-";
const DATE_PREFIX_LEN: usize = 11;
const YEAR_START: usize = 0;
const YEAR_END: usize = 4;
const FIRST_DASH: usize = 4;
const MONTH_START: usize = 5;
const MONTH_END: usize = 7;
const SECOND_DASH: usize = 7;
const DAY_START: usize = 8;
const DAY_END: usize = 10;
const THIRD_DASH: usize = 10;
const MIN_CHANGE_NAME_LEN: usize = 1;
const REQUIREMENT_PREFIX: &str = "r[";
const REQUIREMENT_SUFFIX: char = ']';
const FORBIDDEN_DURABLE_SPEC_MARKERS: &[&str] = &[
    "VERDICT: FAIL",
    "Result: FAIL",
    ".cairn/archive/",
    ".cairn/changes/",
    // The pre-Cairn location of archived change evidence.
    "openspec/changes/archive/",
    "closeout-validation.log",
    "baseline-validation.log",
    "implementation-validation.log",
    // Steps of the modularity package template: obligations on one change's own process, not
    // behavior the accepted spec can require.
    "change starts or finishes",
    "migration slice is selected",
    "the slice SHALL name",
    "the change SHALL name",
    "WHEN behavior is classified",
    "package checks SHALL prove",
];
/// Change-local traceability lines that belong in delta specs only; a line starting with one
/// of these in an accepted spec leaked from a delta sync. The spec template writes them as
/// list items, so a leading bullet does not hide them.
const FORBIDDEN_DURABLE_SPEC_LINE_PREFIXES: &[&str] = &["Trace:", "Verification:"];
const LIST_BULLETS: &[&str] = &["- ", "* ", "+ "];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub require_no_active_changes: bool,
    pub archive_name_prefix: Option<String>,
}

impl Options {
    pub const fn default_gate() -> Self {
        Self {
            require_no_active_changes: false,
            archive_name_prefix: None,
        }
    }

    pub const fn final_closeout() -> Self {
        Self {
            require_no_active_changes: true,
            archive_name_prefix: None,
        }
    }

    pub fn for_archive_prefix(prefix: impl Into<String>) -> Self {
        Self {
            require_no_active_changes: false,
            archive_name_prefix: Some(prefix.into()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeltaSpec {
    pub archive_name: String,
    pub relative_spec_path: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptedSpecInput {
    pub relative_spec_path: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchivedTasksInput {
    pub archive_name: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub active_changes: Vec<String>,
    pub archive_names: Vec<String>,
    pub delta_specs: Vec<DeltaSpec>,
    pub accepted_specs: Vec<AcceptedSpecInput>,
    pub archived_tasks: Vec<ArchivedTasksInput>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub active_change_count: usize,
    pub archive_count: usize,
    pub archive_spec_count: usize,
    pub accepted_spec_count: usize,
    pub materialized_requirement_count: usize,
    pub archived_tasks_count: usize,
}

struct ActiveChangeDeletionPolicyInput<'a> {
    active_changes: &'a [String],
    require_no_active_changes: bool,
}

struct NamingPolicy<'a> {
    archive_names: &'a [String],
}

struct MaterializationPolicy<'a> {
    delta_specs: &'a [DeltaSpec],
    accepted_specs: &'a [AcceptedSpecInput],
    archive_name_prefix: &'a Option<String>,
}

struct StalePolicy<'a> {
    accepted_specs: &'a [AcceptedSpecInput],
}

struct ArchivedTasksPolicy<'a> {
    archived_tasks: &'a [ArchivedTasksInput],
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("active Cairn changes remain during final closeout: {changes}")]
    ActiveChangesRemain { changes: String },
    #[error("archive uses epoch fallback date: {archive}")]
    EpochArchiveName { archive: String },
    #[error("archive name must use YYYY-MM-DD-change convention: {archive}")]
    InvalidArchiveDateName { archive: String },
    #[error("accepted spec missing for archived delta {archive}/{relative_spec_path}")]
    MissingAcceptedSpec {
        archive: String,
        relative_spec_path: String,
    },
    #[error(
        "accepted spec {relative_spec_path} missing requirement {requirement_id} from archive {archive}"
    )]
    MissingMaterializedRequirement {
        archive: String,
        relative_spec_path: String,
        requirement_id: String,
    },
    #[error("accepted spec {relative_spec_path} contains transient closeout marker {marker}")]
    DurableSpecForbiddenMarker {
        relative_spec_path: String,
        marker: &'static str,
    },
    #[error(
        "accepted spec {relative_spec_path}:{line} starts with change-local traceability marker {marker}"
    )]
    DurableSpecForbiddenLineMarker {
        relative_spec_path: String,
        line: usize,
        marker: &'static str,
    },
    #[error(
        ".cairn/archive/{archive}/tasks.md:{line} references the active change directory .cairn/changes/; point at the archived path instead"
    )]
    ArchivedTasksActiveChangeReference { archive: String, line: usize },
    #[error("missing Cairn directory: {path}")]
    MissingDirectory { path: &'static str },
    #[error("failed to read {path}: {message}")]
    Read { path: String, message: String },
    #[error("failed to inspect path {path}: {message}")]
    Path { path: String, message: String },
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn success_message() -> &'static str {
    SUCCESS_MESSAGE
}

pub fn check(repo_root: &std::path::Path, options: &Options) -> Result<Report> {
    let input = io::load(repo_root)?;
    validate(&input, options)
}

pub fn validate(input: &Input, options: &Options) -> Result<Report> {
    debug_assert!(input
        .delta_specs
        .iter()
        .all(|spec| !spec.archive_name.is_empty()));
    debug_assert!(input
        .accepted_specs
        .iter()
        .all(|spec| !spec.relative_spec_path.is_empty()));

    rules::validate_active_change_deletion_policy(&ActiveChangeDeletionPolicyInput {
        active_changes: &input.active_changes,
        require_no_active_changes: options.require_no_active_changes,
    })?;
    rules::validate_names(&NamingPolicy {
        archive_names: &input.archive_names,
    })?;
    let materialized_requirement_count = rules::validate_materialization(&MaterializationPolicy {
        delta_specs: &input.delta_specs,
        accepted_specs: &input.accepted_specs,
        archive_name_prefix: &options.archive_name_prefix,
    })?;
    rules::validate_stale_reference_scan_policy(&StalePolicy {
        accepted_specs: &input.accepted_specs,
    })?;
    rules::validate_archived_task_references(&ArchivedTasksPolicy {
        archived_tasks: &input.archived_tasks,
    })?;

    Ok(Report {
        active_change_count: input.active_changes.len(),
        archive_count: input.archive_names.len(),
        archived_tasks_count: input.archived_tasks.len(),
        archive_spec_count: input.delta_specs.len(),
        accepted_spec_count: input.accepted_specs.len(),
        materialized_requirement_count,
    })
}

#[cfg(test)]
fn validate_active_change_policy(active_changes: &[String], options: &Options) -> Result<()> {
    rules::validate_active_change_deletion_policy(&ActiveChangeDeletionPolicyInput {
        active_changes,
        require_no_active_changes: options.require_no_active_changes,
    })
}

#[cfg(test)]
fn validate_name_list(archive_names: &[String]) -> Result<()> {
    rules::validate_names(&NamingPolicy { archive_names })
}

#[cfg(test)]
fn validate_materialized_delta_specs(
    delta_specs: &[DeltaSpec],
    accepted_specs: &[AcceptedSpecInput],
    archive_name_prefix: &Option<String>,
) -> Result<usize> {
    rules::validate_materialization(&MaterializationPolicy {
        delta_specs,
        accepted_specs,
        archive_name_prefix,
    })
}

#[cfg(test)]
fn validate_durable_spec_texts(accepted_specs: &[AcceptedSpecInput]) -> Result<()> {
    rules::validate_stale_reference_scan_policy(&StalePolicy { accepted_specs })
}

#[path = "hygiene/rules.rs"]
mod rules;

#[path = "hygiene/io.rs"]
mod io;

#[cfg(test)]
#[path = "hygiene/tests.rs"]
mod tests;
