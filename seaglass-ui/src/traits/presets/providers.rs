//! In-memory and unavailable preset storage backends.

/// In-memory preset storage for testing.
#[derive(Clone, Default)]
pub struct MemoryPresetStorage {
    presets: std::sync::Arc<
        std::sync::RwLock<std::collections::HashMap<String, super::StoredPreset>>,
    >,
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
    ) -> std::sync::RwLockReadGuard<'_, std::collections::HashMap<String, super::StoredPreset>> {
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
    ) -> std::sync::RwLockWriteGuard<'_, std::collections::HashMap<String, super::StoredPreset>> {
        match self.presets.write() {
            Ok(presets) => presets,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// Create a new empty storage.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with initial presets.
    pub fn with_presets(presets: Vec<super::StoredPreset>) -> Self {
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

impl super::PresetStorage for MemoryPresetStorage {
    fn save_preset(&mut self, preset: super::StoredPreset) -> Result<(), super::PresetStorageError> {
        self.presets
            .write()
            .map_err(|_| super::PresetStorageError::Other("Failed to acquire write lock".to_string()))?
            .insert(preset.info.name.clone(), preset);
        Ok(())
    }

    fn load_preset(&self, name: &str) -> Result<super::StoredPreset, super::PresetStorageError> {
        self.presets
            .read()
            .map_err(|_| super::PresetStorageError::Other("Failed to acquire read lock".to_string()))?
            .get(name)
            .cloned()
            .ok_or_else(|| super::PresetStorageError::NotFound(name.to_string()))
    }

    fn delete_preset(&mut self, name: &str) -> Result<(), super::PresetStorageError> {
        let mut presets = self
            .presets
            .write()
            .map_err(|_| super::PresetStorageError::Other("Failed to acquire write lock".to_string()))?;

        if let Some(preset) = presets.get(name) {
            if preset.info.is_builtin {
                return Err(super::PresetStorageError::InvalidName(
                    "Cannot delete built-in preset".to_string(),
                ));
            }
        }
        presets
            .remove(name)
            .ok_or_else(|| super::PresetStorageError::NotFound(name.to_string()))?;
        Ok(())
    }

    fn list_presets(&self) -> Result<Vec<super::PresetInfo>, super::PresetStorageError> {
        let mut presets: Vec<super::PresetInfo> = self
            .presets
            .read()
            .map_err(|_| super::PresetStorageError::Other("Failed to acquire read lock".to_string()))?
            .values()
            .map(|p| p.info.clone())
            .collect();
        presets.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(presets)
    }

    fn rename_preset_at(
        &mut self,
        names: super::PresetNames<'_>,
        now: u64,
    ) -> Result<(), super::PresetStorageError> {
        let super::PresetNames { source: old_name, destination: new_name } = names;
        let mut presets = self
            .presets
            .write()
            .map_err(|_| super::PresetStorageError::Other("Failed to acquire write lock".to_string()))?;
        let preset = presets
            .get(old_name)
            .ok_or_else(|| super::PresetStorageError::NotFound(old_name.to_string()))?;
        if preset.info.is_builtin {
            return Err(super::PresetStorageError::InvalidName(
                "Cannot rename built-in preset".to_string(),
            ));
        }
        if old_name == new_name {
            return Ok(());
        }
        if new_name.trim().is_empty() || presets.contains_key(new_name) {
            return Err(super::PresetStorageError::InvalidName(format!(
                "Invalid or existing destination preset '{new_name}'"
            )));
        }
        let Some(mut preset) = presets.remove(old_name) else {
            return Err(super::PresetStorageError::NotFound(old_name.to_string()));
        };
        preset.info.name = new_name.to_string();
        preset.info.modified_at = now;
        presets.insert(new_name.to_string(), preset);
        Ok(())
    }

    fn get_storage_stats(&self) -> Result<super::StorageStats, super::PresetStorageError> {
        let presets = self.read_presets_recover();

        Ok(super::StorageStats {
            preset_count: presets.len(),
            bytes_used: None,
            quota: None,
            is_persistent: false,
        })
    }
}

/// No-op storage that always fails.
///
/// Useful as a default when no storage is configured.
#[derive(Clone, Copy, Default)]
pub struct NoopPresetStorage;

impl super::PresetStorage for NoopPresetStorage {
    fn save_preset(&mut self, _preset: super::StoredPreset) -> Result<(), super::PresetStorageError> {
        Err(super::PresetStorageError::StorageUnavailable(
            "No storage configured".to_string(),
        ))
    }

    fn load_preset(&self, name: &str) -> Result<super::StoredPreset, super::PresetStorageError> {
        Err(super::PresetStorageError::NotFound(name.to_string()))
    }

    fn delete_preset(&mut self, name: &str) -> Result<(), super::PresetStorageError> {
        Err(super::PresetStorageError::NotFound(name.to_string()))
    }

    fn list_presets(&self) -> Result<Vec<super::PresetInfo>, super::PresetStorageError> {
        Ok(Vec::new())
    }

    fn rename_preset_at(
        &mut self,
        _names: super::PresetNames<'_>,
        _now: u64,
    ) -> Result<(), super::PresetStorageError> {
        Err(super::PresetStorageError::StorageUnavailable(
            "No storage configured".to_string(),
        ))
    }

    fn get_storage_stats(&self) -> Result<super::StorageStats, super::PresetStorageError> {
        Err(super::PresetStorageError::StorageUnavailable(
            "No storage configured".to_string(),
        ))
    }
}
