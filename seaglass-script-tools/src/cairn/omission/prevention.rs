const METRICS_DOC: &str = "docs/review-metrics-omission-prevention.md";
const ACTIVE_CHANGES_DIR: &str = ".cairn/changes";
const SUCCESS_MESSAGE: &str = "cairn omission prevention ok: metrics traceability evidence";
const TASK_FILE_NAME: &str = "tasks.md";
const DESIGN_FILE_NAME: &str = "design.md";
const REQUIREMENT_REFERENCE_MARKER: &str = "r[";
const TRACE_MARKER: &str = "Trace:";
const VERIFICATION_MARKER: &str = "Verification:";
const FINAL_RECEIPT_MARKER: &str = "evidence/final/";
const CAIRN_VALIDATE_COMMAND: &str = "nix run .#cairn -- validate --root .";
const DIFF_CHECK_COMMAND: &str = "git diff --check";
const UNKNOWN_CHANGE_NAME: &str = "<unknown>";
const LINE_NUMBER_BASE: usize = 1;
const NEARBY_BLOCK_LINE_COUNT: usize = 4;
const CHECKED_TASK_INCREMENT: usize = 1;
const REQUIRED_DESIGN_MARKERS: &[&str] = &[
    "## Verification Plan",
    CAIRN_VALIDATE_COMMAND,
    DIFF_CHECK_COMMAND,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub metrics_doc: &'static str,
    pub active_changes_checked: usize,
    pub task_files_checked: usize,
    pub design_files_checked: usize,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("missing active Cairn changes directory")]
    MissingActiveChangesDir,
    #[error("failed to read {path}: {message}")]
    Read { path: String, message: String },
    #[error("active Cairn change {change} is missing {file}")]
    MissingChangeFile { change: String, file: &'static str },
    #[error("task in {path} line {line} is missing requirement reference r[...]")]
    TaskMissingRequirementRef { path: String, line: usize },
    #[error("task in {path} line {line} is missing nearby Trace line")]
    TaskMissingTrace { path: String, line: usize },
    #[error("task in {path} line {line} is missing nearby Verification line")]
    TaskMissingVerification { path: String, line: usize },
    #[error("closeout task in {path} line {line} is missing final evidence/final receipt")]
    CloseoutMissingFinalReceipt { path: String, line: usize },
    #[error("closeout task in {path} line {line} is missing Cairn validation command")]
    CloseoutMissingCairnValidate { path: String, line: usize },
    #[error("closeout task in {path} line {line} is missing git diff --check")]
    CloseoutMissingDiffCheck { path: String, line: usize },
    #[error("design {path} missing verification marker: {marker}")]
    DesignMissingVerificationMarker { path: String, marker: &'static str },
}

pub fn success_message() -> &'static str {
    SUCCESS_MESSAGE
}

pub fn check(repo_root: &std::path::Path) -> Result<Report, Error> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(repo_root.components().next().is_some());

    let changes = active_changes(repo_root)?;
    let mut task_files_checked = 0usize;
    let mut design_files_checked = 0usize;

    for change_path in &changes {
        let change = change_name(change_path);
        let tasks_path = change_path.join(TASK_FILE_NAME);
        let design_path = change_path.join(DESIGN_FILE_NAME);
        if !tasks_path.is_file() {
            return Err(Error::MissingChangeFile {
                change,
                file: TASK_FILE_NAME,
            });
        }
        if !design_path.is_file() {
            return Err(Error::MissingChangeFile {
                change,
                file: DESIGN_FILE_NAME,
            });
        }
        check_tasks(&tasks_path)?;
        task_files_checked = task_files_checked.saturating_add(CHECKED_TASK_INCREMENT);
        check_design(&design_path)?;
        design_files_checked = design_files_checked.saturating_add(CHECKED_TASK_INCREMENT);
    }

    Ok(Report {
        metrics_doc: METRICS_DOC,
        active_changes_checked: changes.len(),
        task_files_checked,
        design_files_checked,
    })
}


fn active_changes(repo_root: &std::path::Path) -> Result<Vec<std::path::PathBuf>, Error> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!ACTIVE_CHANGES_DIR.is_empty());

    let changes_dir = repo_root.join(ACTIVE_CHANGES_DIR);
    if !changes_dir.is_dir() {
        return Err(Error::MissingActiveChangesDir);
    }
    let entries = std::fs::read_dir(&changes_dir).map_err(|error| Error::Read {
        path: ACTIVE_CHANGES_DIR.to_string(),
        message: error.to_string(),
    })?;
    let (entry_lower_bound, _) = entries.size_hint();
    let mut changes = Vec::with_capacity(entry_lower_bound);
    for entry in entries {
        let entry = entry.map_err(|error| Error::Read {
            path: ACTIVE_CHANGES_DIR.to_string(),
            message: error.to_string(),
        })?;
        let path = entry.path();
        if path.is_dir() {
            changes.push(path);
        }
    }
    changes.sort();
    Ok(changes)
}

fn check_tasks(path: &std::path::Path) -> Result<(), Error> {
    debug_assert!(!path.as_os_str().is_empty());
    debug_assert!(NEARBY_BLOCK_LINE_COUNT > 0);

    let content = read_to_string(path)?;
    let lines: Vec<&str> = content.lines().collect();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        if !is_checkbox_task(trimmed) {
            continue;
        }
        let line_number = index.saturating_add(LINE_NUMBER_BASE);
        let path_display = path.display().to_string();
        if !line.contains(REQUIREMENT_REFERENCE_MARKER) {
            return Err(Error::TaskMissingRequirementRef {
                path: path_display,
                line: line_number,
            });
        }
        let nearby = nearby_block(&lines, index);
        if !nearby
            .iter()
            .any(|candidate| candidate.contains(TRACE_MARKER))
        {
            return Err(Error::TaskMissingTrace {
                path: path_display,
                line: line_number,
            });
        }
        if !nearby
            .iter()
            .any(|candidate| candidate.contains(VERIFICATION_MARKER))
        {
            return Err(Error::TaskMissingVerification {
                path: path_display,
                line: line_number,
            });
        }
        if is_closeout_task(trimmed) {
            let joined = nearby.join("\n");
            if !joined.contains(FINAL_RECEIPT_MARKER) {
                return Err(Error::CloseoutMissingFinalReceipt {
                    path: path_display,
                    line: line_number,
                });
            }
            if !joined.contains(CAIRN_VALIDATE_COMMAND) {
                return Err(Error::CloseoutMissingCairnValidate {
                    path: path_display,
                    line: line_number,
                });
            }
            if !joined.contains(DIFF_CHECK_COMMAND) {
                return Err(Error::CloseoutMissingDiffCheck {
                    path: path_display,
                    line: line_number,
                });
            }
        }
    }
    Ok(())
}

fn check_design(path: &std::path::Path) -> Result<(), Error> {
    let content = read_to_string(path)?;
    for marker in REQUIRED_DESIGN_MARKERS {
        if !content.contains(marker) {
            return Err(Error::DesignMissingVerificationMarker {
                path: path.display().to_string(),
                marker,
            });
        }
    }
    Ok(())
}

fn read_to_string(path: &std::path::Path) -> Result<String, Error> {
    std::fs::read_to_string(path).map_err(|error| Error::Read {
        path: path.display().to_string(),
        message: error.to_string(),
    })
}

fn nearby_block<'a>(lines: &'a [&'a str], index: usize) -> Vec<&'a str> {
    lines
        .iter()
        .skip(index)
        .take(NEARBY_BLOCK_LINE_COUNT)
        .copied()
        .collect::<Vec<_>>()
}

fn is_closeout_task(trimmed: &str) -> bool {
    trimmed.contains("final focused verification")
        || trimmed.contains("sync/archive")
        || trimmed.contains("Closeout")
}

fn is_checkbox_task(trimmed: &str) -> bool {
    trimmed.starts_with("- [ ]") || trimmed.starts_with("- [x]")
}

fn change_name(path: &std::path::Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(UNKNOWN_CHANGE_NAME)
        .to_string()
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
