//! Preset Storage Trait
//!
//! Provides an abstraction for persisting and loading layout presets,
//! enabling different storage backends (localStorage, IndexedDB, file system, etc.).

/// Error type for preset storage operations
#[derive(Debug, Clone, thiserror::Error)]
pub enum PresetStorageError {
    /// Preset not found
    #[error("Preset '{0}' not found")]
    NotFound(String),

    /// Storage not available
    #[error("Storage not available: {0}")]
    StorageUnavailable(String),

    /// Serialization error
    #[error("Serialization error: {0}")]
    SerializationError(String),

    /// Deserialization error
    #[error("Deserialization error: {0}")]
    DeserializationError(String),

    /// Storage quota exceeded
    #[error("Storage quota exceeded")]
    QuotaExceeded,

    /// Invalid preset name
    #[error("Invalid preset name: {0}")]
    InvalidName(String),

    /// Other error
    #[error("{0}")]
    Other(String),
}

/// Information about a stored preset
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct PresetInfo {
    /// Unique name/identifier for the preset
    pub name: String,

    /// Optional human-readable description
    pub description: Option<String>,

    /// When the preset was created (Unix timestamp)
    pub created_at: u64,

    /// When the preset was last modified (Unix timestamp)
    pub modified_at: u64,

    /// Whether this is a built-in preset (cannot be deleted)
    pub is_builtin: bool,

    /// Optional tags for categorization
    pub tags: Vec<String>,

    /// Optional thumbnail or preview data
    pub thumbnail: Option<String>,
}

impl PresetInfo {
    /// Pure constructor accepting a pre-captured timestamp (functional core)
    pub fn new_at(name: impl Into<String>, now: u64) -> Self {
        Self {
            name: name.into(),
            description: None,
            created_at: now,
            modified_at: now,
            is_builtin: false,
            tags: Vec::new(),
            thumbnail: None,
        }
    }

    /// Set the description
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Mark as builtin
    pub fn as_builtin(mut self) -> Self {
        self.is_builtin = true;
        self
    }

    /// Add tags
    pub fn with_tags(mut self, tags: Vec<String>) -> Self {
        self.tags = tags;
        self
    }
}

/// A stored layout preset
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct StoredPreset {
    /// Preset metadata
    pub info: PresetInfo,

    /// The serialized layout data (JSON string)
    pub layout_data: String,

    /// Optional panel configurations
    pub panel_configs: Option<std::collections::HashMap<String, serde_json::Value>>,
}

/// Named source and destination for preset rename or duplication.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresetNames<'a> {
    pub source: &'a str,
    pub destination: &'a str,
}

/// Trait for preset storage implementations
///
/// This trait abstracts layout preset persistence, allowing different
/// storage backends (localStorage, IndexedDB, file system, etc.).
pub trait PresetStorage: Clone + 'static {
    /// Save a layout preset
    fn save_preset(&mut self, preset: StoredPreset) -> Result<(), PresetStorageError>;

    /// Load a layout preset by name
    fn load_preset(&self, name: &str) -> Result<StoredPreset, PresetStorageError>;

    /// Delete a layout preset by name
    fn delete_preset(&mut self, name: &str) -> Result<(), PresetStorageError>;

    /// List all available presets
    fn list_presets(&self) -> Result<Vec<PresetInfo>, PresetStorageError>;

    /// Rename a mutable source to an unoccupied destination. Preflight rejections
    /// must leave both entries unchanged. In-memory providers may move under one
    /// lock; backends without multi-key transactions must attempt to roll back a
    /// written destination if source deletion fails and report rollback failure
    /// explicitly. Cross-process atomicity is not guaranteed by this trait.
    fn rename_preset_at(&mut self, names: PresetNames<'_>, now: u64)
        -> Result<(), PresetStorageError>;

    /// Return actual provider statistics or an error if they cannot be read.
    fn get_storage_stats(&self) -> Result<StorageStats, PresetStorageError>;
}

/// Derived conveniences for any preset storage provider.
pub trait PresetStorageExt: PresetStorage {
    /// Check whether loading a preset succeeds. Use `load_preset` for typed errors.
    fn preset_exists(&self, name: &str) -> bool;

    /// Duplicate an existing preset without mutating or replacing its source.
    fn duplicate_preset_at(&mut self, names: PresetNames<'_>, now: u64)
        -> Result<(), PresetStorageError>;
}

impl<T: PresetStorage> PresetStorageExt for T {
    fn preset_exists(&self, name: &str) -> bool {
        self.load_preset(name).is_ok()
    }

    fn duplicate_preset_at(
        &mut self,
        names: PresetNames<'_>,
        now: u64,
    ) -> Result<(), PresetStorageError> {
        let PresetNames { source: name, destination: new_name } = names;
        let mut preset = self.load_preset(name)?;
        match self.load_preset(new_name) {
            Ok(_) => {
                return Err(PresetStorageError::InvalidName(format!(
                    "Preset '{new_name}' already exists"
                )));
            }
            Err(PresetStorageError::NotFound(_)) => {}
            Err(error) => return Err(error),
        }
        preset.info.name = new_name.to_string();
        preset.info.is_builtin = false;
        preset.info.created_at = now;
        preset.info.modified_at = now;
        self.save_preset(preset)
    }
}

/// Storage statistics
#[derive(Debug, Clone, Default)]
pub struct StorageStats {
    /// Number of stored presets
    pub preset_count: usize,

    /// Total storage used in bytes, if the provider measures it.
    pub bytes_used: Option<usize>,

    /// Storage quota in bytes (if applicable)
    pub quota: Option<usize>,

    /// Whether storage is persistent
    pub is_persistent: bool,
}

mod providers;
pub use providers::{MemoryPresetStorage, NoopPresetStorage};

#[cfg(test)]
mod tests;
