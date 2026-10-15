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

/// Trait for preset storage implementations
///
/// This trait abstracts layout preset persistence, allowing different
/// storage backends (localStorage, IndexedDB, file system, etc.).
///
/// ## Example Implementation (In-Memory)
///
/// ```ignore
/// #[derive(Clone, Default)]
/// pub struct MemoryPresetStorage {
///     presets: Arc<RwLock<std::collections::HashMap<String, StoredPreset>>>,
/// }
///
/// impl PresetStorage for MemoryPresetStorage {
///     fn save_preset(&mut self, preset: StoredPreset) -> Result<(), PresetStorageError> {
///         self.presets.write().unwrap().insert(preset.info.name.clone(), preset);
///         Ok(())
///     }
///     // ...
/// }
/// ```
pub trait PresetStorage: Clone + 'static {
    /// Save a layout preset
    fn save_preset(&mut self, preset: StoredPreset) -> Result<(), PresetStorageError>;

    /// Load a layout preset by name
    fn load_preset(&self, name: &str) -> Result<StoredPreset, PresetStorageError>;

    /// Delete a layout preset by name
    fn delete_preset(&mut self, name: &str) -> Result<(), PresetStorageError>;

    /// List all available presets
    fn list_presets(&self) -> Result<Vec<PresetInfo>, PresetStorageError>;

    /// Check if a preset exists
    fn preset_exists(&self, name: &str) -> bool {
        self.load_preset(name).is_ok()
    }

    /// Rename a preset with an explicit timestamp.
    fn rename_preset_at(
        &mut self,
        old_name: &str,
        new_name: &str,
        now: u64,
    ) -> Result<(), PresetStorageError> {
        let mut preset = self.load_preset(old_name)?;
        preset.info.name = new_name.to_string();
        preset.info.modified_at = now;
        self.save_preset(preset)?;
        self.delete_preset(old_name)?;
        Ok(())
    }

    /// Duplicate a preset with a new name and explicit timestamp.
    fn duplicate_preset_at(
        &mut self,
        name: &str,
        new_name: &str,
        now: u64,
    ) -> Result<(), PresetStorageError> {
        let mut preset = self.load_preset(name)?;
        preset.info.name = new_name.to_string();
        preset.info.is_builtin = false;
        preset.info.created_at = now;
        preset.info.modified_at = now;
        self.save_preset(preset)
    }

    /// Get storage statistics
    fn get_storage_stats(&self) -> StorageStats {
        StorageStats::default()
    }
}

/// Storage statistics
#[derive(Debug, Clone, Default)]
pub struct StorageStats {
    /// Number of stored presets
    pub preset_count: usize,

    /// Total storage used in bytes
    pub bytes_used: usize,

    /// Storage quota in bytes (if applicable)
    pub quota: Option<usize>,

    /// Whether storage is persistent
    pub is_persistent: bool,
}

/// In-memory preset storage for testing
#[derive(Clone, Default)]
pub struct MemoryPresetStorage {
    presets: std::sync::Arc<std::sync::RwLock<std::collections::HashMap<String, StoredPreset>>>,
}

impl MemoryPresetStorage {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "read-lock acquisition and poisoned-lock recovery are runtime synchronization operations"
        )
    )]
    fn read_presets_recover(
        &self,
    ) -> std::sync::RwLockReadGuard<'_, std::collections::HashMap<String, StoredPreset>> {
        match self.presets.read() {
            Ok(presets) => presets,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "write-lock acquisition and poisoned-lock recovery are runtime synchronization operations"
        )
    )]
    fn write_presets_recover(
        &self,
    ) -> std::sync::RwLockWriteGuard<'_, std::collections::HashMap<String, StoredPreset>> {
        match self.presets.write() {
            Ok(presets) => presets,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// Create a new empty storage
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with initial presets
    pub fn with_presets(presets: Vec<StoredPreset>) -> Self {
        let storage = Self::new();
        {
            let mut map = storage.write_presets_recover();
            for preset in presets {
                map.insert(preset.info.name.clone(), preset);
            }
        }
        storage
    }
}

impl PresetStorage for MemoryPresetStorage {
    fn save_preset(&mut self, preset: StoredPreset) -> Result<(), PresetStorageError> {
        self.presets
            .write()
            .map_err(|_| PresetStorageError::Other("Failed to acquire write lock".to_string()))?
            .insert(preset.info.name.clone(), preset);
        Ok(())
    }

    fn load_preset(&self, name: &str) -> Result<StoredPreset, PresetStorageError> {
        self.presets
            .read()
            .map_err(|_| PresetStorageError::Other("Failed to acquire read lock".to_string()))?
            .get(name)
            .cloned()
            .ok_or_else(|| PresetStorageError::NotFound(name.to_string()))
    }

    fn delete_preset(&mut self, name: &str) -> Result<(), PresetStorageError> {
        let mut presets = self
            .presets
            .write()
            .map_err(|_| PresetStorageError::Other("Failed to acquire write lock".to_string()))?;

        if let Some(preset) = presets.get(name) {
            if preset.info.is_builtin {
                return Err(PresetStorageError::InvalidName(
                    "Cannot delete built-in preset".to_string(),
                ));
            }
        }
        presets
            .remove(name)
            .ok_or_else(|| PresetStorageError::NotFound(name.to_string()))?;
        Ok(())
    }

    fn list_presets(&self) -> Result<Vec<PresetInfo>, PresetStorageError> {
        let mut presets: Vec<PresetInfo> = self
            .presets
            .read()
            .map_err(|_| PresetStorageError::Other("Failed to acquire read lock".to_string()))?
            .values()
            .map(|p| p.info.clone())
            .collect();
        presets.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(presets)
    }

    fn get_storage_stats(&self) -> StorageStats {
        let presets = self.read_presets_recover();

        StorageStats {
            preset_count: presets.len(),
            bytes_used: 0, // Not tracked for in-memory storage
            quota: None,
            is_persistent: false,
        }
    }
}

/// No-op storage that always fails
///
/// Useful as a default when no storage is configured.
#[derive(Clone, Copy, Default)]
pub struct NoopPresetStorage;

impl PresetStorage for NoopPresetStorage {
    fn save_preset(&mut self, _preset: StoredPreset) -> Result<(), PresetStorageError> {
        Err(PresetStorageError::StorageUnavailable(
            "No storage configured".to_string(),
        ))
    }

    fn load_preset(&self, name: &str) -> Result<StoredPreset, PresetStorageError> {
        Err(PresetStorageError::NotFound(name.to_string()))
    }

    fn delete_preset(&mut self, name: &str) -> Result<(), PresetStorageError> {
        Err(PresetStorageError::NotFound(name.to_string()))
    }

    fn list_presets(&self) -> Result<Vec<PresetInfo>, PresetStorageError> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored_preset(name: &str) -> StoredPreset {
        StoredPreset {
            info: PresetInfo::new_at(name, 1),
            layout_data: format!("layout:{name}"),
            panel_configs: None,
        }
    }

    #[test]
    fn memory_preset_storage_lists_presets_in_name_order() {
        let storage = MemoryPresetStorage::with_presets(vec![
            stored_preset("gamma"),
            stored_preset("alpha"),
            stored_preset("beta"),
        ]);

        let preset_names: Vec<String> = storage
            .list_presets()
            .unwrap()
            .into_iter()
            .map(|preset| preset.name)
            .collect();

        assert_eq!(preset_names, vec!["alpha", "beta", "gamma"]);
    }
}
