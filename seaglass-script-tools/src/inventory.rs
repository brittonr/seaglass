#[derive(Debug, Clone, Copy, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ScriptStatus {
    Pending,
    CompatibilityLauncher,
    Migrated,
    Removed,
    NonRuntimeException,
}

fn missing_optional_string() -> Option<String> {
    None
}

#[derive(Debug, Clone, serde::Deserialize, PartialEq, Eq)]
pub struct ScriptEntry {
    pub path: String,
    pub status: ScriptStatus,
    #[serde(default = "missing_optional_string")]
    pub rust_implementation: Option<String>,
    #[serde(default = "missing_optional_string")]
    pub category: Option<String>,
}

#[derive(Debug, Clone, serde::Deserialize, PartialEq, Eq)]
pub struct Catalog {
    pub schema_version: u32,
    pub scripts: Vec<ScriptEntry>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not read inventory {path}: {source}")]
    ReadInventory {
        path: String,
        source: std::io::Error,
    },
    #[error("could not parse inventory {path}: {source}")]
    ParseInventory {
        path: String,
        source: serde_json::Error,
    },
    #[error("could not read scripts directory {path}: {source}")]
    ReadScriptsDir {
        path: String,
        source: std::io::Error,
    },
    #[error("could not list tracked shell/python scripts with git: {0}")]
    ListTrackedScripts(String),
    #[error("inventory check failed:\n{0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub total_entries: usize,
    pub pending: usize,
    pub compatibility_launchers: usize,
    pub migrated: usize,
    pub removed: usize,
    pub non_runtime_exceptions: usize,
    pub live_shell_or_python: usize,
}

pub fn read(path: &std::path::Path) -> Result<Catalog> {
    let content = std::fs::read_to_string(path).map_err(|source| Error::ReadInventory {
        path: path.display().to_string(),
        source,
    })?;
    serde_json::from_str(&content).map_err(|source| Error::ParseInventory {
        path: path.display().to_string(),
        source,
    })
}

struct Errors {
    items: Vec<String>,
}

impl Errors {
    fn new() -> Self {
        Self {
            items: Vec::with_capacity(INVENTORY_ERROR_CAPACITY),
        }
    }

    fn push(&mut self, message: String) {
        self.items.push(message);
    }

    fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    fn join(&self, separator: &str) -> String {
        self.items.join(separator)
    }
}

const INVENTORY_ERROR_CAPACITY: usize = 128;

/// Categories a `non-runtime-exception` entry may declare:
/// - `archived-note`: a dated record kept with its evidence; nothing runs it.
/// - `language-template`: a plugin template in another language that users copy.
/// - `test-tool`: test infrastructure that harnesses launch; not a repository gate.
/// - `operator-tool`: a manual operator script that no hook, flake check, CI rail, or other
///   script invokes; [`validate`] rejects one that a rail source names.
pub const NON_RUNTIME_CATEGORIES: &[&str] = &[
    "archived-note",
    "language-template",
    "test-tool",
    OPERATOR_TOOL,
];
pub const OPERATOR_TOOL: &str = "operator-tool";
/// Tracked paths (files, or directories ending in `/`) whose contents invoke repository rails.
pub const RAIL_SOURCES: &[&str] = &[
    ".pre-commit-config.yaml",
    "flake.nix",
    "nix/",
    ".github/",
    "scripts/",
];

pub fn validate(repo_root: &std::path::Path, inventory: &Catalog) -> Result<Report> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(inventory.scripts.len() <= inventory.scripts.capacity());

    let live_scripts = scan::tracked_shell_and_python_scripts(repo_root)?;
    let mut by_path: std::collections::BTreeMap<&str, &ScriptEntry> =
        std::collections::BTreeMap::new();
    let mut errors = Errors::new();

    if inventory.schema_version != 1 {
        errors.push(format!(
            "unsupported schema_version {}; expected 1",
            inventory.schema_version
        ));
    }

    for entry in &inventory.scripts {
        if by_path.insert(&entry.path, entry).is_some() {
            errors.push(format!("duplicate inventory entry: {}", entry.path));
        }

        rules::entry_shape(repo_root, entry, &mut errors);
    }

    if inventory
        .scripts
        .iter()
        .any(|entry| entry.category.as_deref() == Some(OPERATOR_TOOL))
    {
        rules::operator_tools_uninvoked(repo_root, inventory, &mut errors);
    }

    for live_script in &live_scripts {
        if !by_path.contains_key(live_script.as_str()) {
            errors.push(format!(
                "unclassified live shell/python script: {live_script}"
            ));
        }
    }

    for entry in &inventory.scripts {
        let is_live = live_scripts.contains(&entry.path);
        match entry.status {
            ScriptStatus::Pending => errors.push(format!(
                "pending non-Rust script is not allowed: {}",
                entry.path
            )),
            ScriptStatus::CompatibilityLauncher if !is_live => errors.push(format!(
                "compatibility launcher is not present on disk: {}",
                entry.path
            )),
            ScriptStatus::Migrated if is_live => errors.push(format!(
                "migrated script still exists as shell/python behavior owner: {}",
                entry.path
            )),
            ScriptStatus::Removed if is_live => errors.push(format!(
                "removed script still exists on disk: {}",
                entry.path
            )),
            ScriptStatus::NonRuntimeException if !is_live => errors.push(format!(
                "non-runtime exception is not a live tracked script: {}",
                entry.path
            )),
            ScriptStatus::CompatibilityLauncher
            | ScriptStatus::Migrated
            | ScriptStatus::Removed
            | ScriptStatus::NonRuntimeException => {}
        }
    }

    if !errors.is_empty() {
        return Err(Error::Invalid(errors.join("\n")));
    }

    Ok(rules::report(inventory, live_scripts.len()))
}

pub fn default_path(repo_root: &std::path::Path) -> std::path::PathBuf {
    repo_root.join("scripts/script-rust-migration-inventory.json")
}

#[path = "inventory/rules.rs"]
mod rules;
#[path = "inventory/scan.rs"]
mod scan;

#[cfg(test)]
#[path = "inventory/tests.rs"]
mod tests;
