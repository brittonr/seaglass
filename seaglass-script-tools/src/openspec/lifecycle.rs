const ACTIVE_CHANGE_LIMIT: usize = 4096;
const ALL_ARG: &str = "--all";
const ARCHIVE_DIR: &str = "archive";
const CAIRN_CHANGES_DIR: &str = ".cairn/changes";
const CAIRN_PACKAGE: &str = ".#cairn";
const CURRENT_CHANGE_PREFIX: &str = "- Current change:";
const CURRENT_DIR: &str = ".";
const DONE_DIR: &str = "_done";
const DRAIN_STATE_FILE: &str = ".drain-state.md";
const NIX_BIN: &str = "nix";
const OPENSPEC_BIN: &str = "openspec";
const OPENSPEC_CHANGES_DIR: &str = "openspec/changes";
const ROOT_ARG: &str = "--root";
const STRICT_ARG: &str = "--strict";
const VALIDATE_ARG: &str = "validate";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub repo_root: std::path::PathBuf,
    pub skip_openspec_validate: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub active_changes: Vec<String>,
}

impl Report {
    pub fn active_change_count(&self) -> u64 {
        len_to_count(self.active_changes.len())
    }
}

fn len_to_count(len: usize) -> u64 {
    match u64::try_from(len) {
        Ok(value) => value,
        Err(_) => u64::MAX,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    Cairn,
    OpenSpec,
}

impl Layout {
    fn active_changes_dir(self, repo_root: &std::path::Path) -> std::path::PathBuf {
        match self {
            Self::Cairn => repo_root.join(CAIRN_CHANGES_DIR),
            Self::OpenSpec => repo_root.join(OPENSPEC_CHANGES_DIR),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("missing Cairn or OpenSpec changes directory under {0}")]
    MissingChangesDir(String),
    #[error("could not canonicalize repository root {path}: {source}")]
    CanonicalizeRoot {
        path: String,
        source: std::io::Error,
    },
    #[error("could not read OpenSpec changes directory {path}: {source}")]
    ReadChangesDir {
        path: String,
        source: std::io::Error,
    },
    #[error("could not inspect OpenSpec change entry in {path}: {source}")]
    InspectChangeEntry {
        path: String,
        source: std::io::Error,
    },
    #[error("could not read drain state {path}: {source}")]
    ReadDrainState {
        path: String,
        source: std::io::Error,
    },
    #[error("{path} exists but does not declare '- Current change:'")]
    MissingCurrentChange { path: String },
    #[error("stale drain state points at archived change: {0}")]
    ArchivedDrainState(String),
    #[error("drain state points at missing active change: {0}")]
    MissingActiveChange(String),
    #[error("too many active changes under {path}; limit is {limit}")]
    TooManyActiveChanges { path: String, limit: usize },
    #[error(transparent)]
    Command(#[from] crate::command::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn check(options: &Options) -> Result<Report> {
    let repo_root = canonicalize_root(&options.repo_root)?;
    let layout = detect_layout(&repo_root)?;
    let changes_dir = layout.active_changes_dir(&repo_root);
    validate_drain_state(layout, &changes_dir)?;
    let active_changes = collect_active_changes(&changes_dir)?;
    validate_external_tools(
        layout,
        &repo_root,
        &active_changes,
        options.skip_openspec_validate,
    )?;
    Ok(Report { active_changes })
}

fn canonicalize_root(repo_root: &std::path::Path) -> Result<std::path::PathBuf> {
    std::fs::canonicalize(repo_root).map_err(|source| Error::CanonicalizeRoot {
        path: repo_root.display().to_string(),
        source,
    })
}

fn detect_layout(repo_root: &std::path::Path) -> Result<Layout> {
    if repo_root.join(CAIRN_CHANGES_DIR).is_dir() {
        return Ok(Layout::Cairn);
    }
    if repo_root.join(OPENSPEC_CHANGES_DIR).is_dir() {
        return Ok(Layout::OpenSpec);
    }
    Err(Error::MissingChangesDir(repo_root.display().to_string()))
}

fn validate_external_tools(
    layout: Layout,
    repo_root: &std::path::Path,
    active_changes: &[String],
    skip_openspec_validate: bool,
) -> Result<()> {
    if skip_openspec_validate {
        return Ok(());
    }
    match layout {
        Layout::Cairn => validate_cairn(repo_root),
        Layout::OpenSpec => validate_active_changes(repo_root, active_changes),
    }
}

fn validate_cairn(repo_root: &std::path::Path) -> Result<()> {
    crate::command::Spec::new(NIX_BIN)
        .arg("run")
        .arg(CAIRN_PACKAGE)
        .arg("--")
        .arg(VALIDATE_ARG)
        .arg(ROOT_ARG)
        .arg(CURRENT_DIR)
        .current_dir(repo_root)
        .run()?;
    Ok(())
}

fn validate_active_changes(repo_root: &std::path::Path, active_changes: &[String]) -> Result<()> {
    for change in active_changes {
        crate::command::Spec::new(OPENSPEC_BIN)
            .arg(VALIDATE_ARG)
            .arg(change)
            .arg(STRICT_ARG)
            .current_dir(repo_root)
            .run()?;
    }
    validate_tree(repo_root)
}

fn validate_tree(repo_root: &std::path::Path) -> Result<()> {
    crate::command::Spec::new(OPENSPEC_BIN)
        .arg(VALIDATE_ARG)
        .arg(ALL_ARG)
        .current_dir(repo_root)
        .run()?;
    Ok(())
}

fn validate_drain_state(layout: Layout, changes_dir: &std::path::Path) -> Result<()> {
    if layout == Layout::Cairn {
        return Ok(());
    }
    let state_file = changes_dir.join(DRAIN_STATE_FILE);
    if !state_file.is_file() {
        return Ok(());
    }
    let state_content = read_drain_state(&state_file)?;
    let current_change = parse_required_current_change(&state_content, &state_file)?;
    validate_state_change_exists(changes_dir, current_change)
}

fn read_drain_state(state_file: &std::path::Path) -> Result<String> {
    std::fs::read_to_string(state_file).map_err(|source| Error::ReadDrainState {
        path: state_file.display().to_string(),
        source,
    })
}

fn parse_required_current_change<'a>(
    state_content: &'a str,
    state_file: &std::path::Path,
) -> Result<&'a str> {
    let current_change =
        parse_current_change(state_content).ok_or_else(|| Error::MissingCurrentChange {
            path: state_file.display().to_string(),
        })?;
    Ok(normalize_archive_change(current_change))
}

fn normalize_archive_change(current_change: &str) -> &str {
    current_change
        .strip_prefix("archive/")
        .unwrap_or(current_change)
}

fn validate_state_change_exists(changes_dir: &std::path::Path, change: &str) -> Result<()> {
    if changes_dir.join(ARCHIVE_DIR).join(change).is_dir() {
        return Err(Error::ArchivedDrainState(change.to_owned()));
    }
    if !changes_dir.join(change).is_dir() {
        return Err(Error::MissingActiveChange(change.to_owned()));
    }
    Ok(())
}

fn parse_current_change(state_content: &str) -> Option<&str> {
    state_content.lines().find_map(|line| {
        line.strip_prefix(CURRENT_CHANGE_PREFIX)
            .map(str::trim)
            .filter(|change| !change.is_empty())
    })
}

fn collect_active_changes(changes_dir: &std::path::Path) -> Result<Vec<String>> {
    let entries = read_changes_dir(changes_dir)?;
    let mut active_changes = Vec::with_capacity(ACTIVE_CHANGE_LIMIT);
    for entry in entries {
        let entry = inspect_change_entry(changes_dir, entry)?;
        let path = entry.path();
        let Some(name) = active_change_name(&path) else {
            continue;
        };
        ensure_active_change_capacity(&active_changes, changes_dir)?;
        active_changes.push(name.to_owned());
    }
    active_changes.sort();
    Ok(active_changes)
}

fn read_changes_dir(changes_dir: &std::path::Path) -> Result<std::fs::ReadDir> {
    std::fs::read_dir(changes_dir).map_err(|source| Error::ReadChangesDir {
        path: changes_dir.display().to_string(),
        source,
    })
}

fn inspect_change_entry(
    changes_dir: &std::path::Path,
    entry: std::result::Result<std::fs::DirEntry, std::io::Error>,
) -> Result<std::fs::DirEntry> {
    entry.map_err(|source| Error::InspectChangeEntry {
        path: changes_dir.display().to_string(),
        source,
    })
}

fn active_change_name(path: &std::path::Path) -> Option<&str> {
    if !path.is_dir() {
        return None;
    }
    let name = path.file_name().and_then(|name| name.to_str())?;
    if is_reserved_change_dir(name) {
        return None;
    }
    Some(name)
}

fn is_reserved_change_dir(name: &str) -> bool {
    matches!(name, ARCHIVE_DIR | DONE_DIR)
}

fn ensure_active_change_capacity(
    active_changes: &[String],
    changes_dir: &std::path::Path,
) -> Result<()> {
    if active_changes.len() < ACTIVE_CHANGE_LIMIT {
        return Ok(());
    }
    Err(Error::TooManyActiveChanges {
        path: changes_dir.display().to_string(),
        limit: ACTIVE_CHANGE_LIMIT,
    })
}

#[cfg(test)]
mod tests;
