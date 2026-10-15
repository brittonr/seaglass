#[path = "hygiene/markers.rs"]
mod markers;

const ACTIVE_CHANGES_DIR: &str = ".cairn/changes";
const ACTIVE_CHANGE_CAPACITY: usize = 32;
const REVIEW_INDEX_RELATIVE_PATH: &str = "evidence/review-index.md";
const REVIEW_HYGIENE_DOC: &str = "docs/review-evidence-hygiene.md";
const SUCCESS_MESSAGE: &str = "review evidence hygiene ok";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub active_changes_checked: usize,
    pub review_indexes_checked: usize,
    pub hygiene_doc: &'static str,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("missing review evidence hygiene doc: {0}")]
    MissingHygieneDoc(String),
    #[error("review evidence hygiene doc missing marker: {0}")]
    MissingDocMarker(&'static str),
    #[error("missing active Cairn changes directory")]
    MissingActiveChangesDir,
    #[error("failed to read {path}: {message}")]
    Read { path: String, message: String },
    #[error("active Cairn change {change} is missing evidence/review-index.md")]
    MissingReviewIndex { change: String },
    #[error("review index {path} missing marker: {marker}")]
    MissingReviewIndexMarker { path: String, marker: &'static str },
    #[error("review index {path} has forbidden marker: {marker}")]
    ForbiddenReviewIndexMarker { path: String, marker: &'static str },
    #[error(
        "review index {path} mentions autoresearch.jsonl without required checkpoint marker: {marker}"
    )]
    MissingAutoresearchCheckpointMarker { path: String, marker: &'static str },
    #[error("review index {path} has checked tasks without ## Task proof map")]
    MissingTaskProofMap { path: String },
    #[error("review index {path} task proof map is missing marker: {marker}")]
    MissingTaskProofMapMarker { path: String, marker: &'static str },
    #[error("review index {path} uses completion rail as sole task proof: {line}")]
    CompletionRailOnlyTaskProof { path: String, line: String },
}

pub fn success_message() -> &'static str {
    SUCCESS_MESSAGE
}

pub fn check(repo_root: &std::path::Path) -> Result<Report, Error> {
    check_doc(repo_root)?;
    let changes = active_changes(repo_root)?;
    let mut review_indexes_checked = 0usize;

    for change_path in &changes {
        let change = change_name(change_path);
        let review_index = change_path.join(REVIEW_INDEX_RELATIVE_PATH);
        if !review_index.is_file() {
            return Err(Error::MissingReviewIndex { change });
        }
        check_index(&review_index)?;
        review_indexes_checked += 1;
    }

    Ok(Report {
        active_changes_checked: changes.len(),
        review_indexes_checked,
        hygiene_doc: REVIEW_HYGIENE_DOC,
    })
}

fn check_doc(repo_root: &std::path::Path) -> Result<(), Error> {
    let path = repo_root.join(REVIEW_HYGIENE_DOC);
    let content = std::fs::read_to_string(&path)
        .map_err(|_| Error::MissingHygieneDoc(REVIEW_HYGIENE_DOC.to_string()))?;
    check_doc_content(&content)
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
    let mut changes = Vec::with_capacity(ACTIVE_CHANGE_CAPACITY);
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

fn check_index(path: &std::path::Path) -> Result<(), Error> {
    let content = read_to_string(path)?;
    check_index_content(path, &content)
}

fn check_doc_content(content: &str) -> Result<(), Error> {
    for marker in markers::REQUIRED_DOC {
        if !content.contains(marker) {
            return Err(Error::MissingDocMarker(marker));
        }
    }
    Ok(())
}

fn check_index_content(path: &std::path::Path, content: &str) -> Result<(), Error> {
    for marker in markers::REQUIRED_INDEX {
        require_marker(MarkerCheck {
            path,
            content,
            marker,
        })?;
    }
    if !markers::RAIL.iter().any(|marker| content.contains(marker)) {
        return Err(Error::MissingReviewIndexMarker {
            path: path.display().to_string(),
            marker: "Saved/Required Seaglass rail marker",
        });
    }
    check_forbidden_markers(path, content)?;
    check_autoresearch_checkpoint(path, content)?;
    check_completion_rail_task_proof(path, content)
}

struct MarkerCheck<'a> {
    path: &'a std::path::Path,
    content: &'a str,
    marker: &'static str,
}

fn require_marker(check: MarkerCheck<'_>) -> Result<(), Error> {
    if check.content.contains(check.marker) {
        Ok(())
    } else {
        Err(Error::MissingReviewIndexMarker {
            path: check.path.display().to_string(),
            marker: check.marker,
        })
    }
}

fn check_forbidden_markers(path: &std::path::Path, content: &str) -> Result<(), Error> {
    let lowered = content.to_lowercase();
    for marker in markers::FORBIDDEN_INDEX {
        if lowered.contains(marker) {
            return Err(Error::ForbiddenReviewIndexMarker {
                path: path.display().to_string(),
                marker,
            });
        }
    }
    Ok(())
}

fn check_autoresearch_checkpoint(path: &std::path::Path, content: &str) -> Result<(), Error> {
    if !content.contains(markers::AUTORESEARCH) {
        return Ok(());
    }
    let lowered = content.to_lowercase();
    for marker in markers::AUTORESEARCH_REQUIRED {
        if !lowered.contains(marker) {
            return Err(Error::MissingAutoresearchCheckpointMarker {
                path: path.display().to_string(),
                marker,
            });
        }
    }
    Ok(())
}

fn check_completion_rail_task_proof(path: &std::path::Path, content: &str) -> Result<(), Error> {
    debug_assert!(!path.as_os_str().is_empty());
    debug_assert!(content.is_char_boundary(content.len()));

    let Some(checked_tasks) = section_body(SectionSearch {
        content,
        heading: markers::CHECKED_TASK_SECTION,
    }) else {
        return Ok(());
    };
    if !checked_tasks
        .lines()
        .any(|line| line.trim_start().starts_with(markers::CHECKED_TASK_PREFIX))
    {
        return Ok(());
    }

    let Some(task_proof_map) = section_body(SectionSearch {
        content,
        heading: markers::TASK_PROOF_MAP_SECTION,
    }) else {
        return Err(Error::MissingTaskProofMap {
            path: path.display().to_string(),
        });
    };
    let lowered_map = task_proof_map.to_lowercase();
    if !lowered_map.contains(markers::COMPLETION_RAIL_SCOPE) {
        return Err(Error::MissingTaskProofMapMarker {
            path: path.display().to_string(),
            marker: markers::COMPLETION_RAIL_SCOPE,
        });
    }
    for line in task_proof_map
        .lines()
        .filter(|line| is_task_proof_line(line))
    {
        if proof_line_uses_completion_rail_only(line) {
            return Err(Error::CompletionRailOnlyTaskProof {
                path: path.display().to_string(),
                line: line.to_string(),
            });
        }
    }
    Ok(())
}

struct SectionSearch<'a> {
    content: &'a str,
    heading: &'static str,
}

fn section_body(search: SectionSearch<'_>) -> Option<&str> {
    let (_, after_heading) = search.content.split_once(search.heading)?;
    let section_end = match after_heading.find(markers::NEXT_MARKDOWN_SECTION) {
        Some(index) => index,
        None => after_heading.len(),
    };
    Some(&after_heading[..section_end])
}

fn is_task_proof_line(line: &str) -> bool {
    line.contains(markers::TASK_REQUIREMENT) && line.contains(markers::TASK_PROOF_EVIDENCE)
}

fn proof_line_uses_completion_rail_only(line: &str) -> bool {
    let lowered = line.to_lowercase();
    let has_completion_rail = markers::COMPLETION_RAIL_PROOF
        .iter()
        .any(|marker| lowered.contains(marker));
    let has_non_rail = markers::NON_RAIL_PROOF
        .iter()
        .any(|marker| lowered.contains(marker));
    has_completion_rail && !has_non_rail
}

fn read_to_string(path: &std::path::Path) -> Result<String, Error> {
    std::fs::read_to_string(path).map_err(|error| Error::Read {
        path: path.display().to_string(),
        message: error.to_string(),
    })
}

fn change_name(path: &std::path::Path) -> String {
    match path.file_name().and_then(|name| name.to_str()) {
        Some(name) => name.to_string(),
        None => "<unknown>".to_string(),
    }
}

#[cfg(test)]
#[path = "hygiene/tests.rs"]
mod tests;
