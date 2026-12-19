//! Imperative shell: persistent preset storage with platform-specific backends.
//!
//! Provides cross-platform persistence for layout presets using:
//! - localStorage on WASM/browser
//! - File system on native platforms
//!
//! r[impl platform-compat.trait-seams.storage-preset]
//! r[verify platform-compat.trait-seams.storage-preset.inventory]
//! r[impl platform-compat.trait-seams.storage-preset.adapter]
//! r[verify platform-compat.trait-seams.storage-preset.failures]

#![allow(dead_code)]

use docking_layout::flexible_layout::{CustomPresetData, LayoutTree};
use seaglass_platform::providers::{storage::StorageProvider, ProviderError};
use seaglass_ui::traits::{
    PresetInfo as UiPresetInfo, PresetNames, PresetStorage, PresetStorageError, StorageStats,
    StoredPreset,
};
use std::sync::{Arc, Mutex, MutexGuard};

const DEFAULT_UI_PRESET_TIMESTAMP_MILLIS: u64 = 0;

/// Service for persisting layout presets
pub struct Store {
    /// In-memory cache
    memory_storage: std::sync::Arc<docking_layout::flexible_layout::PresetStorage>,
    /// Platform storage provider
    #[allow(dead_code)]
    storage_provider: Box<dyn seaglass_platform::providers::storage::StorageProvider + Send + Sync>,
}

impl Store {
    /// Create new preset storage service with platform-appropriate storage
    pub fn new() -> Self {
        Self::with_memory_storage(std::sync::Arc::new(
            docking_layout::flexible_layout::PresetStorage::new(),
        ))
    }

    /// Create with existing memory storage (for sharing between components)
    pub fn with_memory_storage(
        memory_storage: std::sync::Arc<docking_layout::flexible_layout::PresetStorage>,
    ) -> Self {
        let storage_provider: Box<dyn StorageProvider + Send + Sync> =
            Self::create_platform_storage();
        Self::with_memory_storage_and_provider(memory_storage, storage_provider)
    }

    pub(crate) fn with_memory_storage_and_provider(
        memory_storage: std::sync::Arc<docking_layout::flexible_layout::PresetStorage>,
        storage_provider: Box<dyn StorageProvider + Send + Sync>,
    ) -> Self {
        let mut service = Self {
            memory_storage,
            storage_provider,
        };

        // Load persisted presets into memory on startup
        if let Err(e) = service.load_all_from_storage() {
            tracing::warn!("Failed to load presets from storage: {}", e);
        }

        service
    }

    /// Create platform-appropriate storage provider
    fn create_platform_storage() -> Box<dyn StorageProvider + Send + Sync> {
        #[cfg(target_arch = "wasm32")]
        {
            Box::new(seaglass_platform::providers::storage::LocalStorageProvider::new())
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            // Use a directory in the user's config folder
            let base_path = dirs::config_dir()
                .unwrap_or_else(|| std::path::PathBuf::from("."))
                .join("seaglass")
                .join("presets");

            Box::new(seaglass_platform::providers::storage::FileStorageProvider::new(base_path))
        }
    }

    /// Save a preset to both memory and persistent storage
    pub fn save_preset(
        &mut self,
        name: String,
        layout: docking_layout::flexible_layout::LayoutTree,
    ) -> seaglass_platform::providers::ProviderResult<()> {
        let timestamp_millis = crate::time::unix_timestamp_millis();
        let preset_data = docking_layout::flexible_layout::CustomPresetData::new_at(
            name.clone(),
            layout,
            timestamp_millis,
        );

        // Save to memory
        self.memory_storage.save_preset_data(preset_data.clone());

        // Persist to storage
        self.persist_preset(&preset_data)?;

        tracing::info!("Saved layout preset: {}", name);
        Ok(())
    }

    /// Save a preset with full metadata
    pub fn save_preset_data(
        &mut self,
        preset_data: docking_layout::flexible_layout::CustomPresetData,
    ) -> seaglass_platform::providers::ProviderResult<()> {
        let name = preset_data.name.clone();

        // Save to memory
        self.memory_storage.save_preset_data(preset_data.clone());

        // Persist to storage
        self.persist_preset(&preset_data)?;

        tracing::info!("Saved layout preset: {}", name);
        Ok(())
    }

    /// Persist a single preset to storage
    fn persist_preset(
        &self,
        preset_data: &docking_layout::flexible_layout::CustomPresetData,
    ) -> seaglass_platform::providers::ProviderResult<()> {
        let key = seaglass_ui_model::docking::preset_storage_key(&preset_data.name);
        let json = serde_json::to_string(preset_data).map_err(|e| {
            seaglass_platform::providers::ProviderError::StorageError(format!(
                "JSON serialize error: {e}"
            ))
        })?;

        self.storage_provider.set_json(
            seaglass_platform::providers::storage::StorageJsonWriteRequest {
                key: &key,
                json_value: &json,
            },
        )
    }

    /// Load a preset by name (from memory cache)
    pub fn load_preset(&self, name: &str) -> Option<docking_layout::flexible_layout::LayoutTree> {
        self.memory_storage.load_preset(name)
    }

    /// Load a preset with full metadata
    pub fn load_preset_data(
        &self,
        name: &str,
    ) -> Option<docking_layout::flexible_layout::CustomPresetData> {
        self.memory_storage.load_preset_data(name)
    }

    /// List all preset names
    pub fn list_presets(&self) -> Vec<String> {
        self.memory_storage.list_presets()
    }

    /// List all presets with metadata
    pub fn list_preset_infos(&self) -> Vec<docking_layout::flexible_layout::CustomPresetData> {
        self.memory_storage.list_preset_infos()
    }

    /// Delete a preset from both memory and storage
    pub fn delete_preset(
        &mut self,
        name: &str,
    ) -> seaglass_platform::providers::ProviderResult<bool> {
        let is_deleted = self.memory_storage.delete_preset(name);

        if is_deleted {
            let key = seaglass_ui_model::docking::preset_storage_key(name);
            self.storage_provider.remove(&key)?;
            tracing::info!("Deleted layout preset: {}", name);
        }

        Ok(is_deleted)
    }

    /// Check if a preset exists
    pub fn has_preset(&self, name: &str) -> bool {
        self.memory_storage.has_preset(name)
    }

    /// Get preset count.
    pub(crate) fn count(&self) -> u32 {
        self.memory_storage.count()
    }

    /// Load all presets from persistent storage into memory.
    pub(crate) fn load_all_from_storage(
        &mut self,
    ) -> seaglass_platform::providers::ProviderResult<usize> {
        let mut keys = self.storage_provider.keys()?;
        keys.sort();
        let mut loaded_count = 0;

        for key in keys {
            if key.starts_with(seaglass_ui_model::docking::PRESET_STORAGE_KEY_PREFIX) {
                if let Ok(Some(json)) = self.storage_provider.get_json(&key) {
                    match serde_json::from_str::<docking_layout::flexible_layout::CustomPresetData>(
                        &json,
                    ) {
                        Ok(preset_data) => {
                            self.memory_storage.save_preset_data(preset_data);
                            loaded_count += 1;
                        }
                        Err(e) => {
                            tracing::warn!("Failed to parse preset {}: {}", key, e);
                        }
                    }
                }
            }
        }

        tracing::info!("Loaded {} presets from storage", loaded_count);
        Ok(loaded_count)
    }

    /// Sync all memory presets to storage (for manual sync).
    pub(crate) fn sync_to_storage(&self) -> seaglass_platform::providers::ProviderResult<usize> {
        let presets = self.memory_storage.list_preset_infos();
        let mut synced_count = 0;

        for preset_data in presets {
            if self.persist_preset(&preset_data).is_ok() {
                synced_count += 1;
            }
        }

        tracing::info!("Synced {} presets to storage", synced_count);
        Ok(synced_count)
    }

    /// Export all presets as JSON backup
    pub fn export_all_as_json(&self) -> Result<String, String> {
        self.memory_storage.export_all_as_json()
    }

    /// Import presets from JSON backup.
    pub(crate) fn import_from_json(&mut self, json: &str) -> Result<u32, String> {
        let count = self.memory_storage.import_from_json(json)?;

        // Persist all imported presets.
        for preset_data in self.memory_storage.list_preset_infos() {
            if let Err(error) = self.persist_preset(&preset_data) {
                tracing::warn!(
                    "Failed to persist imported preset {}: {}",
                    preset_data.name,
                    error
                );
            }
        }

        Ok(count)
    }

    /// Get a reference to the memory storage (for sharing with other components)
    pub fn memory_storage(
        &self,
    ) -> &std::sync::Arc<docking_layout::flexible_layout::PresetStorage> {
        &self.memory_storage
    }
}

/// Cloneable adapter exposing web preset storage through the UI preset trait.
#[derive(Clone)]
pub struct WebPresetStorageAdapter {
    store: Arc<Mutex<Store>>,
}

impl WebPresetStorageAdapter {
    pub fn new(store: Store) -> Self {
        Self {
            store: Arc::new(Mutex::new(store)),
        }
    }

    pub fn from_shared(store: Arc<Mutex<Store>>) -> Self {
        Self { store }
    }

    fn lock_store(&self) -> Result<MutexGuard<'_, Store>, PresetStorageError> {
        self.store.lock().map_err(|_| {
            PresetStorageError::StorageUnavailable("preset store lock poisoned".to_string())
        })
    }
}

impl Default for WebPresetStorageAdapter {
    fn default() -> Self {
        Self::new(Store::new())
    }
}

impl PresetStorage for WebPresetStorageAdapter {
    fn save_preset(&mut self, preset: StoredPreset) -> Result<(), PresetStorageError> {
        let preset_data = stored_preset_to_custom(preset)?;
        let mut store = self.lock_store()?;
        store
            .save_preset_data(preset_data)
            .map_err(provider_error_to_preset_error)
    }

    fn load_preset(&self, name: &str) -> Result<StoredPreset, PresetStorageError> {
        let store = self.lock_store()?;
        let preset_data = store
            .load_preset_data(name)
            .ok_or_else(|| PresetStorageError::NotFound(name.to_string()))?;
        custom_preset_to_stored(preset_data)
    }

    fn delete_preset(&mut self, name: &str) -> Result<(), PresetStorageError> {
        let mut store = self.lock_store()?;
        let is_deleted = store
            .delete_preset(name)
            .map_err(provider_error_to_preset_error)?;
        if is_deleted {
            return Ok(());
        }

        Err(PresetStorageError::NotFound(name.to_string()))
    }

    fn list_presets(&self) -> Result<Vec<UiPresetInfo>, PresetStorageError> {
        let store = self.lock_store()?;
        Ok(store
            .list_preset_infos()
            .into_iter()
            .map(custom_preset_to_info)
            .collect())
    }

    fn rename_preset_at(
        &mut self,
        names: PresetNames<'_>,
        now: u64,
    ) -> Result<(), PresetStorageError> {
        let PresetNames { source: old_name, destination: new_name } = names;
        let store = self.lock_store()?;
        let mut preset = store
            .load_preset_data(old_name)
            .ok_or_else(|| PresetStorageError::NotFound(old_name.to_string()))?;
        if old_name == new_name {
            return Ok(());
        }
        if new_name.trim().is_empty() || store.has_preset(new_name) {
            return Err(PresetStorageError::InvalidName(format!(
                "Invalid or existing destination preset '{new_name}'"
            )));
        }
        preset.name = new_name.to_string();
        preset.saved_at = Some(now);

        // Keep the memory cache unchanged until both persistent operations succeed.
        store
            .persist_preset(&preset)
            .map_err(provider_error_to_preset_error)?;
        let old_key = seaglass_ui_model::docking::preset_storage_key(old_name);
        if let Err(error) = store.storage_provider.remove(&old_key) {
            let new_key = seaglass_ui_model::docking::preset_storage_key(new_name);
            if let Err(rollback_error) = store.storage_provider.remove(&new_key) {
                return Err(PresetStorageError::Other(format!(
                    "Failed to delete source preset '{old_name}' ({error}); destination '{new_name}' rollback also failed ({rollback_error})"
                )));
            }
            return Err(provider_error_to_preset_error(error));
        }
        store.memory_storage.delete_preset(old_name);
        store.memory_storage.save_preset_data(preset);
        Ok(())
    }

    fn get_storage_stats(&self) -> Result<StorageStats, PresetStorageError> {
        let store = self.lock_store()?;
        Ok(StorageStats {
            preset_count: preset_count_as_usize(store.count()),
            bytes_used: None,
            quota: None,
            is_persistent: true,
        })
    }
}

fn provider_error_to_preset_error(error: ProviderError) -> PresetStorageError {
    match error {
        ProviderError::StorageError(message)
        | ProviderError::ProviderNotAvailable(message)
        | ProviderError::ConfigurationError(message) => {
            PresetStorageError::StorageUnavailable(message)
        }
        ProviderError::FileSystemError(message) => PresetStorageError::StorageUnavailable(message),
        ProviderError::CacheError(message) => PresetStorageError::Other(message),
    }
}

fn stored_preset_to_custom(preset: StoredPreset) -> Result<CustomPresetData, PresetStorageError> {
    if preset.info.name.trim().is_empty() {
        return Err(PresetStorageError::InvalidName(preset.info.name));
    }

    let layout: LayoutTree = serde_json::from_str(&preset.layout_data)
        .map_err(|error| PresetStorageError::DeserializationError(error.to_string()))?;
    let mut preset_data =
        CustomPresetData::new_at(preset.info.name, layout, preset.info.modified_at);
    if let Some(description) = preset.info.description {
        preset_data = preset_data.with_description(description);
    }
    Ok(preset_data)
}

fn custom_preset_to_stored(
    preset_data: CustomPresetData,
) -> Result<StoredPreset, PresetStorageError> {
    let layout_data = serde_json::to_string(&preset_data.layout)
        .map_err(|error| PresetStorageError::SerializationError(error.to_string()))?;
    Ok(StoredPreset {
        info: custom_preset_to_info(preset_data.clone()),
        layout_data,
        panel_configs: None,
    })
}

fn custom_preset_to_info(preset_data: CustomPresetData) -> UiPresetInfo {
    let timestamp = preset_data
        .saved_at
        .unwrap_or(DEFAULT_UI_PRESET_TIMESTAMP_MILLIS);
    UiPresetInfo {
        name: preset_data.name,
        description: preset_data.description,
        created_at: timestamp,
        modified_at: timestamp,
        is_builtin: false,
        tags: Vec::new(),
        thumbnail: None,
    }
}

fn preset_count_as_usize(count: u32) -> usize {
    match usize::try_from(count) {
        Ok(value) => value,
        Err(_) => usize::MAX,
    }
}

impl Default for Store {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_ui::traits::PresetStorageExt;
    use seaglass_platform::providers::storage::{MockStorageProvider, StorageJsonWriteRequest};
    use seaglass_platform::providers::ProviderResult;
    use std::collections::HashMap;

    const DUPLICATED_PRESET_NAME: &str = "duplicated";
    const INVALID_LAYOUT_DATA: &str = "not-json";
    const MISSING_PRESET_NAME: &str = "missing";
    const ORIGINAL_PRESET_NAME: &str = "original";
    const RENAMED_PRESET_NAME: &str = "renamed";
    const TEST_DESCRIPTION: &str = "test preset";
    const EXPECTED_LISTED_PRESET_COUNT: usize = 1;
    const TEST_TIMESTAMP: u64 = 1;
    const RENAMED_TIMESTAMP: u64 = 2;
    const DUPLICATED_TIMESTAMP: u64 = 3;

    #[test]
    fn web_adapter_saves_loads_lists_and_deletes_presets() {
        let mut adapter = success_adapter();
        let preset = stored_preset(ORIGINAL_PRESET_NAME);

        adapter
            .save_preset(preset)
            .expect("web adapter should save preset");
        let loaded = adapter
            .load_preset(ORIGINAL_PRESET_NAME)
            .expect("web adapter should load preset");
        let listed = adapter
            .list_presets()
            .expect("web adapter should list presets");
        adapter
            .delete_preset(ORIGINAL_PRESET_NAME)
            .expect("web adapter should delete preset");

        assert_eq!(loaded.info.name, ORIGINAL_PRESET_NAME);
        assert_eq!(listed.len(), EXPECTED_LISTED_PRESET_COUNT);
        assert!(matches!(
            adapter.load_preset(ORIGINAL_PRESET_NAME),
            Err(PresetStorageError::NotFound(_))
        ));
    }

    #[test]
    fn web_adapter_rename_and_duplicate_preserve_preset_operations() {
        let mut adapter = success_adapter();
        adapter
            .save_preset(stored_preset(ORIGINAL_PRESET_NAME))
            .expect("web adapter should save preset");

        adapter
            .rename_preset_at(
                PresetNames {
                    source: ORIGINAL_PRESET_NAME,
                    destination: RENAMED_PRESET_NAME,
                },
                RENAMED_TIMESTAMP,
            )
            .expect("web adapter should rename preset");
        adapter
            .duplicate_preset_at(
                PresetNames {
                    source: RENAMED_PRESET_NAME,
                    destination: DUPLICATED_PRESET_NAME,
                },
                DUPLICATED_TIMESTAMP,
            )
            .expect("web adapter should duplicate preset");
        let listed_names: Vec<String> = adapter
            .list_presets()
            .expect("web adapter should list renamed presets")
            .into_iter()
            .map(|preset| preset.name)
            .collect();

        assert_eq!(
            listed_names,
            vec![
                DUPLICATED_PRESET_NAME.to_string(),
                RENAMED_PRESET_NAME.to_string()
            ]
        );
        assert!(matches!(
            adapter.load_preset(ORIGINAL_PRESET_NAME),
            Err(PresetStorageError::NotFound(_))
        ));
        assert_eq!(
            adapter.get_storage_stats().unwrap().preset_count,
            2,
            "storage statistics must reflect both stored presets"
        );
    }

    #[test]
    fn web_adapter_rename_never_overwrites_an_existing_destination() {
        let mut adapter = success_adapter();
        adapter
            .save_preset(stored_preset(ORIGINAL_PRESET_NAME))
            .expect("save source preset");
        adapter
            .save_preset(stored_preset(RENAMED_PRESET_NAME))
            .expect("save destination preset");

        let error = adapter
            .rename_preset_at(
                PresetNames {
                    source: ORIGINAL_PRESET_NAME,
                    destination: RENAMED_PRESET_NAME,
                },
                RENAMED_TIMESTAMP,
            )
            .expect_err("rename must preserve existing target");

        assert!(matches!(error, PresetStorageError::InvalidName(_)));
        assert_eq!(
            adapter.load_preset(ORIGINAL_PRESET_NAME).unwrap().info.name,
            ORIGINAL_PRESET_NAME
        );
        assert_eq!(
            adapter.load_preset(RENAMED_PRESET_NAME).unwrap().info.name,
            RENAMED_PRESET_NAME
        );
    }

    #[test]
    fn web_adapter_failed_persistence_leaves_source_and_target_unchanged() {
        let mut adapter = success_adapter();
        adapter
            .save_preset(stored_preset(ORIGINAL_PRESET_NAME))
            .expect("save source preset");
        adapter
            .store
            .lock()
            .expect("lock test store")
            .storage_provider = Box::new(MockStorageProvider::new().with_failure());

        let error = adapter
            .rename_preset_at(
                PresetNames {
                    source: ORIGINAL_PRESET_NAME,
                    destination: RENAMED_PRESET_NAME,
                },
                RENAMED_TIMESTAMP,
            )
            .expect_err("failed persistent write must reject rename");

        assert!(matches!(error, PresetStorageError::StorageUnavailable(_)));
        assert_eq!(
            adapter.load_preset(ORIGINAL_PRESET_NAME).unwrap().info.name,
            ORIGINAL_PRESET_NAME
        );
        assert!(matches!(
            adapter.load_preset(RENAMED_PRESET_NAME),
            Err(PresetStorageError::NotFound(_))
        ));
    }

    #[test]
    fn web_adapter_failed_source_deletion_rolls_back_persistent_destination() {
        let saved = Arc::new(Mutex::new(HashMap::new()));
        let old_key = seaglass_ui_model::docking::preset_storage_key(ORIGINAL_PRESET_NAME);
        let new_key = seaglass_ui_model::docking::preset_storage_key(RENAMED_PRESET_NAME);
        let provider = DeleteFailureProvider {
            saved: Arc::clone(&saved),
            old_key: old_key.clone(),
        };
        let mut adapter = WebPresetStorageAdapter::new(test_store(Box::new(provider)));
        adapter
            .save_preset(stored_preset(ORIGINAL_PRESET_NAME))
            .expect("save source preset");

        let error = adapter
            .rename_preset_at(
                PresetNames {
                    source: ORIGINAL_PRESET_NAME,
                    destination: RENAMED_PRESET_NAME,
                },
                RENAMED_TIMESTAMP,
            )
            .expect_err("persistent source deletion must reject rename");

        assert!(matches!(error, PresetStorageError::StorageUnavailable(_)));
        assert!(adapter.load_preset(ORIGINAL_PRESET_NAME).is_ok());
        assert!(matches!(
            adapter.load_preset(RENAMED_PRESET_NAME),
            Err(PresetStorageError::NotFound(_))
        ));
        let Ok(persisted) = saved.lock() else {
            panic!("persistent test store lock should not be poisoned");
        };
        assert!(persisted.contains_key(&old_key));
        assert!(!persisted.contains_key(&new_key));
    }

    #[test]
    fn web_adapter_rejects_invalid_layout_data() {
        let mut adapter = success_adapter();
        let mut preset = stored_preset(ORIGINAL_PRESET_NAME);
        preset.layout_data = INVALID_LAYOUT_DATA.to_string();

        let error = adapter
            .save_preset(preset)
            .expect_err("invalid layout data should fail");

        assert!(matches!(error, PresetStorageError::DeserializationError(_)));
    }

    #[test]
    fn web_adapter_maps_failing_storage_to_typed_error() {
        let mut adapter = failing_adapter();
        let error = adapter
            .save_preset(stored_preset(ORIGINAL_PRESET_NAME))
            .expect_err("failing storage should fail save");

        assert!(matches!(error, PresetStorageError::StorageUnavailable(_)));
    }

    #[test]
    fn web_adapter_delete_missing_returns_not_found() {
        let mut adapter = success_adapter();
        let error = adapter
            .delete_preset(MISSING_PRESET_NAME)
            .expect_err("deleting a missing preset should fail");

        assert!(matches!(error, PresetStorageError::NotFound(_)));
    }

    struct DeleteFailureProvider {
        saved: Arc<Mutex<HashMap<String, String>>>,
        old_key: String,
    }

    impl DeleteFailureProvider {
        fn lock_saved(&self) -> ProviderResult<MutexGuard<'_, HashMap<String, String>>> {
            self.saved.lock().map_err(|_| {
                ProviderError::StorageError("test storage lock poisoned".to_string())
            })
        }
    }

    impl StorageProvider for DeleteFailureProvider {
        fn get_json(&self, key: &str) -> ProviderResult<Option<String>> {
            Ok(self.lock_saved()?.get(key).cloned())
        }

        fn set_json(&self, request: StorageJsonWriteRequest<'_>) -> ProviderResult<()> {
            self.lock_saved()?
                .insert(request.key.to_string(), request.json_value.to_string());
            Ok(())
        }

        fn remove(&self, key: &str) -> ProviderResult<()> {
            if key == self.old_key {
                return Err(ProviderError::StorageError(
                    "injected source deletion failure".to_string(),
                ));
            }
            self.lock_saved()?.remove(key);
            Ok(())
        }

        fn clear(&self) -> ProviderResult<()> {
            self.lock_saved()?.clear();
            Ok(())
        }

        fn is_available(&self) -> bool {
            !self.saved.is_poisoned()
        }

        fn keys(&self) -> ProviderResult<Vec<String>> {
            Ok(self.lock_saved()?.keys().cloned().collect())
        }
    }

    fn success_adapter() -> WebPresetStorageAdapter {
        WebPresetStorageAdapter::new(test_store(Box::new(MockStorageProvider::new())))
    }

    fn failing_adapter() -> WebPresetStorageAdapter {
        WebPresetStorageAdapter::new(test_store(Box::new(
            MockStorageProvider::new().with_failure(),
        )))
    }

    fn test_store(storage_provider: Box<dyn StorageProvider + Send + Sync>) -> Store {
        Store::with_memory_storage_and_provider(
            Arc::new(docking_layout::flexible_layout::PresetStorage::new()),
            storage_provider,
        )
    }

    fn stored_preset(name: &str) -> StoredPreset {
        StoredPreset {
            info: UiPresetInfo::new_at(name, TEST_TIMESTAMP).with_description(TEST_DESCRIPTION),
            layout_data: serde_json::to_string(&LayoutTree::new())
                .expect("layout fixture should serialize"),
            panel_configs: None,
        }
    }
}
