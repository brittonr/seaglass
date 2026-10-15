//! Storage provider traits and implementations for dependency injection.
//!
//! Functional core: [`core`] plans storage keys, file paths, and JSON conversion
//! decisions without touching browser or filesystem APIs.
//!
//! Imperative shell: concrete providers perform localStorage, filesystem, or fake
//! storage effects only after those core plans succeed.

use super::{ProviderError, ProviderResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// Caller-owned facts for one raw JSON storage write.
#[derive(Debug, Clone, Copy)]
pub struct StorageJsonWriteRequest<'a> {
    pub key: &'a str,
    pub json_value: &'a str,
}

/// Pure storage planning helpers shared by concrete provider adapters.
mod core {
    use super::{ProviderError, ProviderResult, StorageJsonWriteRequest};
    use serde::{Deserialize, Serialize};
    use std::ffi::OsStr;
    use std::path::{Path, PathBuf};

    const STORAGE_FILE_EXTENSION: &str = "json";

    /// Validated storage key plan for adapter operations.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct StorageKeyPlan {
        key: String,
    }

    impl StorageKeyPlan {
        /// Return the validated storage key.
        pub fn key(&self) -> &str {
            &self.key
        }
    }

    /// Validated raw JSON write plan.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SetJsonPlan<'a> {
        key: StorageKeyPlan,
        json_value: &'a str,
    }

    impl SetJsonPlan<'_> {
        /// Return the validated storage key plan.
        pub fn key_plan(&self) -> &StorageKeyPlan {
            &self.key
        }

        /// Return the validated storage key.
        pub fn key(&self) -> &str {
            self.key.key()
        }

        /// Return the validated JSON payload.
        pub fn json_value(&self) -> &str {
            self.json_value
        }
    }

    /// Marker plan for keyless storage operations.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct StorageUnitPlan;

    /// Validate and retain a storage key before an adapter performs effects.
    pub fn plan_storage_key(key: &str) -> ProviderResult<StorageKeyPlan> {
        seaglass_platform_core::validate_storage_key(key)
            .map_err(|error| ProviderError::StorageError(error.to_string()))?;
        Ok(StorageKeyPlan {
            key: key.to_string(),
        })
    }

    /// Plan a JSON read operation.
    pub(super) fn plan_get_json(key: &str) -> ProviderResult<StorageKeyPlan> {
        plan_storage_key(key)
    }

    /// Plan a JSON write operation, including payload syntax validation.
    pub(super) fn plan_set_json(
        request: StorageJsonWriteRequest<'_>,
    ) -> ProviderResult<SetJsonPlan<'_>> {
        let key = plan_storage_key(request.key)?;
        validate_json_value(request.json_value)?;
        Ok(SetJsonPlan {
            key,
            json_value: request.json_value,
        })
    }

    /// Plan key removal.
    pub(super) fn plan_remove_key(key: &str) -> ProviderResult<StorageKeyPlan> {
        plan_storage_key(key)
    }

    /// Plan clearing storage.
    pub(super) const fn plan_clear_storage() -> StorageUnitPlan {
        StorageUnitPlan
    }

    /// Plan listing storage keys.
    pub(super) const fn plan_list_keys() -> StorageUnitPlan {
        StorageUnitPlan
    }

    /// Plan a file-storage path from raw facts.
    pub fn plan_file_storage_path(base_path: &Path, key: &str) -> ProviderResult<PathBuf> {
        let key_plan = plan_storage_key(key)?;
        Ok(plan_file_storage_path_for_key(base_path, &key_plan))
    }

    /// Plan a file-storage path from an already validated key.
    pub(super) fn plan_file_storage_path_for_key(
        base_path: &Path,
        key_plan: &StorageKeyPlan,
    ) -> PathBuf {
        base_path.join(storage_file_name(key_plan.key()))
    }

    /// Return true when a path has the storage file extension.
    pub(super) fn has_storage_file_extension(path: &Path) -> bool {
        path.extension() == Some(storage_file_extension())
    }

    /// Recover a storage key from a storage file path when it is representable.
    pub(super) fn storage_key_from_file_path(path: &Path) -> Option<String> {
        if !has_storage_file_extension(path) {
            return None;
        }

        path.file_stem()
            .and_then(OsStr::to_str)
            .map(ToString::to_string)
    }

    /// Return the storage file extension as an OS string.
    pub(super) fn storage_file_extension() -> &'static OsStr {
        OsStr::new(STORAGE_FILE_EXTENSION)
    }

    /// Serialize a typed value to a JSON payload.
    pub fn plan_json_serialize<T>(value: &T) -> ProviderResult<String>
    where
        T: Serialize,
    {
        serde_json::to_string(value)
            .map_err(|error| ProviderError::StorageError(format!("JSON serialize error: {error}")))
    }

    /// Deserialize a typed value from a JSON payload.
    pub fn plan_json_deserialize<T>(json_value: &str) -> ProviderResult<T>
    where
        T: for<'de> Deserialize<'de>,
    {
        serde_json::from_str(json_value).map_err(|error| {
            ProviderError::StorageError(format!("JSON deserialize error: {error}"))
        })
    }

    fn storage_file_name(key: &str) -> String {
        format!("{key}.{STORAGE_FILE_EXTENSION}")
    }

    fn validate_json_value(json_value: &str) -> ProviderResult<()> {
        serde_json::from_str::<serde_json::Value>(json_value)
            .map(|_json| ())
            .map_err(|error| ProviderError::StorageError(format!("JSON value error: {error}")))
    }
}

pub use core::{
    plan_file_storage_path, plan_json_deserialize, plan_json_serialize, plan_storage_key,
    SetJsonPlan, StorageKeyPlan, StorageUnitPlan,
};

/// Abstraction for persistent storage operations.
/// Enables testing without browser APIs and cross-platform storage.
/// Uses JSON strings for dyn compatibility; typed methods are helper methods.
pub trait StorageProvider {
    /// Get a JSON string from storage.
    fn get_json(&self, key: &str) -> ProviderResult<Option<String>>;

    /// Set a JSON string in storage.
    fn set_json(&self, request: StorageJsonWriteRequest<'_>) -> ProviderResult<()>;

    /// Remove a value from storage.
    fn remove(&self, key: &str) -> ProviderResult<()>;

    /// Clear all values from storage.
    fn clear(&self) -> ProviderResult<()>;

    /// Check if storage is available in the current environment.
    fn is_available(&self) -> bool;

    /// Get all keys in storage for debugging and tests.
    fn keys(&self) -> ProviderResult<Vec<String>>;
}

/// Helper functions for typed storage operations.
/// These are not part of the trait to maintain object safety.
impl<T: StorageProvider + ?Sized> StorageProviderExt for T {}

pub trait StorageProviderExt {
    /// Get a value from storage, deserializing it from JSON.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "typed reads safely compose the required raw JSON capability with pure decoding"
        )
    )]
    fn get<T>(&self, key: &str) -> ProviderResult<Option<T>>
    where
        T: for<'de> Deserialize<'de>,
        Self: StorageProvider,
    {
        if let Some(json_str) = self.get_json(key)? {
            core::plan_json_deserialize(&json_str).map(Some)
        } else {
            Ok(None)
        }
    }

    /// Set a value in storage, serializing it to JSON.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "typed writes safely compose pure encoding with the required raw JSON capability"
        )
    )]
    fn set<T>(&self, key: &str, value: &T) -> ProviderResult<()>
    where
        T: Serialize,
        Self: StorageProvider,
    {
        let json_str = core::plan_json_serialize(value)?;
        self.set_json(StorageJsonWriteRequest {
            key,
            json_value: &json_str,
        })
    }
}

/// Production storage provider using browser localStorage.
pub struct LocalStorageProvider;

impl Default for LocalStorageProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl LocalStorageProvider {
    pub fn new() -> Self {
        Self
    }

    #[cfg(target_arch = "wasm32")]
    fn browser_storage() -> ProviderResult<web_sys::Storage> {
        let window = web_sys::window()
            .ok_or_else(|| ProviderError::StorageError("No window object".to_string()))?;

        window
            .local_storage()
            .map_err(|_| ProviderError::StorageError("Failed to get localStorage".to_string()))?
            .ok_or_else(|| ProviderError::StorageError("localStorage not available".to_string()))
    }

    #[cfg(target_arch = "wasm32")]
    fn get_json_with_plan(key: &str) -> ProviderResult<Option<String>> {
        match Self::browser_storage()?.get_item(key) {
            Ok(Some(json_str)) => Ok(Some(json_str)),
            Ok(None) => Ok(None),
            Err(_) => Err(ProviderError::StorageError(
                "Failed to get item from localStorage".to_string(),
            )),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn get_json_with_plan(_key: &str) -> ProviderResult<Option<String>> {
        Err(Self::native_unavailable_error())
    }

    #[cfg(target_arch = "wasm32")]
    fn set_json_with_plan(plan: &core::SetJsonPlan<'_>) -> ProviderResult<()> {
        Self::browser_storage()?
            .set_item(plan.key(), plan.json_value())
            .map_err(|_| {
                ProviderError::StorageError("Failed to set item in localStorage".to_string())
            })
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn set_json_with_plan(_plan: &core::SetJsonPlan<'_>) -> ProviderResult<()> {
        Err(Self::native_unavailable_error())
    }

    #[cfg(target_arch = "wasm32")]
    fn remove_with_plan(key: &str) -> ProviderResult<()> {
        Self::browser_storage()?.remove_item(key).map_err(|_| {
            ProviderError::StorageError("Failed to remove item from localStorage".to_string())
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn remove_with_plan(_key: &str) -> ProviderResult<()> {
        Err(Self::native_unavailable_error())
    }

    #[cfg(target_arch = "wasm32")]
    fn keys_with_plan() -> ProviderResult<Vec<String>> {
        let storage = Self::browser_storage()?;
        let length = storage
            .length()
            .map_err(|_| ProviderError::StorageError("Failed to get storage length".to_string()))?;
        let capacity = usize::try_from(length).map_err(|_| {
            ProviderError::StorageError(
                "localStorage key count exceeds platform capacity".to_string(),
            )
        })?;
        let mut keys = Vec::with_capacity(capacity);

        for index in 0..length {
            if let Ok(Some(key)) = storage.key(index) {
                keys.push(key);
            }
        }

        keys.sort();
        Ok(keys)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn keys_with_plan() -> ProviderResult<Vec<String>> {
        Ok(Vec::new())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn native_unavailable_error() -> ProviderError {
        ProviderError::StorageError("localStorage not available on native platforms".to_string())
    }
}

impl StorageProvider for LocalStorageProvider {
    fn get_json(&self, key: &str) -> ProviderResult<Option<String>> {
        let key_plan = core::plan_get_json(key)?;
        Self::get_json_with_plan(key_plan.key())
    }

    fn set_json(&self, request: StorageJsonWriteRequest<'_>) -> ProviderResult<()> {
        let plan = core::plan_set_json(request)?;
        Self::set_json_with_plan(&plan)
    }

    fn remove(&self, key: &str) -> ProviderResult<()> {
        let key_plan = core::plan_remove_key(key)?;
        Self::remove_with_plan(key_plan.key())
    }

    fn clear(&self) -> ProviderResult<()> {
        let _plan = core::plan_clear_storage();
        Err(ProviderError::StorageError(
            "Clear not implemented in localStorage service".to_string(),
        ))
    }

    fn is_available(&self) -> bool {
        #[cfg(target_arch = "wasm32")]
        {
            web_sys::window()
                .and_then(|window| window.local_storage().ok().flatten())
                .is_some()
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            false
        }
    }

    fn keys(&self) -> ProviderResult<Vec<String>> {
        let _plan = core::plan_list_keys();
        Self::keys_with_plan()
    }
}

/// In-memory storage provider for testing and native environments.
pub struct MockStorageProvider {
    storage: HashMap<String, String>,
    should_fail: bool,
}

impl Default for MockStorageProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl MockStorageProvider {
    pub fn new() -> Self {
        Self {
            storage: HashMap::new(),
            should_fail: false,
        }
    }

    pub fn with_failure(mut self) -> Self {
        self.should_fail = true;
        self
    }

    pub fn with_initial_data(mut self, data: HashMap<String, String>) -> Self {
        self.storage = data;
        self
    }

    /// Access internal storage for testing assertions.
    pub fn get_storage(&self) -> &HashMap<String, String> {
        &self.storage
    }

    /// Set internal storage for testing setup.
    pub fn set_storage(&mut self, storage: HashMap<String, String>) {
        self.storage = storage;
    }

    fn ensure_available(&self) -> ProviderResult<()> {
        if self.should_fail {
            return Err(ProviderError::StorageError(
                "Mock storage failure".to_string(),
            ));
        }

        Ok(())
    }
}

impl StorageProvider for MockStorageProvider {
    fn get_json(&self, key: &str) -> ProviderResult<Option<String>> {
        self.ensure_available()?;
        let key_plan = core::plan_get_json(key)?;
        Ok(self.storage.get(key_plan.key()).cloned())
    }

    fn set_json(&self, request: StorageJsonWriteRequest<'_>) -> ProviderResult<()> {
        self.ensure_available()?;
        let _plan = core::plan_set_json(request)?;
        Ok(())
    }

    fn remove(&self, key: &str) -> ProviderResult<()> {
        self.ensure_available()?;
        let _plan = core::plan_remove_key(key)?;
        Ok(())
    }

    fn clear(&self) -> ProviderResult<()> {
        self.ensure_available()?;
        let _plan = core::plan_clear_storage();
        Ok(())
    }

    fn is_available(&self) -> bool {
        !self.should_fail
    }

    fn keys(&self) -> ProviderResult<Vec<String>> {
        self.ensure_available()?;
        let _plan = core::plan_list_keys();
        let mut keys = Vec::with_capacity(self.storage.len());
        keys.extend(self.storage.keys().cloned());
        keys.sort();
        Ok(keys)
    }
}

/// File-based storage provider for native environments.
pub struct FileStorageProvider {
    base_path: PathBuf,
}

impl FileStorageProvider {
    pub fn new(base_path: impl Into<PathBuf>) -> Self {
        Self {
            base_path: base_path.into(),
        }
    }
}

impl StorageProvider for FileStorageProvider {
    fn get_json(&self, key: &str) -> ProviderResult<Option<String>> {
        let key_plan = core::plan_get_json(key)?;
        let file_path = core::plan_file_storage_path_for_key(&self.base_path, &key_plan);

        if !file_path.exists() {
            return Ok(None);
        }

        let json_str = std::fs::read_to_string(&file_path)
            .map_err(|error| ProviderError::StorageError(format!("File read error: {error}")))?;

        Ok(Some(json_str))
    }

    fn set_json(&self, request: StorageJsonWriteRequest<'_>) -> ProviderResult<()> {
        let plan = core::plan_set_json(request)?;
        let file_path = core::plan_file_storage_path_for_key(&self.base_path, plan.key_plan());

        if let Some(parent) = file_path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| {
                ProviderError::StorageError(format!("Directory creation error: {error}"))
            })?;
        }

        std::fs::write(&file_path, plan.json_value())
            .map_err(|error| ProviderError::StorageError(format!("File write error: {error}")))?;

        Ok(())
    }

    fn remove(&self, key: &str) -> ProviderResult<()> {
        let key_plan = core::plan_remove_key(key)?;
        let file_path = core::plan_file_storage_path_for_key(&self.base_path, &key_plan);

        if file_path.exists() {
            std::fs::remove_file(&file_path).map_err(|error| {
                ProviderError::StorageError(format!("File remove error: {error}"))
            })?;
        }

        Ok(())
    }

    fn clear(&self) -> ProviderResult<()> {
        let _plan = core::plan_clear_storage();
        let entries = std::fs::read_dir(&self.base_path).map_err(|error| {
            ProviderError::StorageError(format!("Directory read error: {error}"))
        })?;

        for entry in entries {
            let entry = entry.map_err(|error| {
                ProviderError::StorageError(format!("Directory entry error: {error}"))
            })?;

            let path = entry.path();
            if path.is_file() && core::has_storage_file_extension(&path) {
                std::fs::remove_file(&path).map_err(|error| {
                    ProviderError::StorageError(format!("File remove error: {error}"))
                })?;
            }
        }

        Ok(())
    }

    fn is_available(&self) -> bool {
        self.base_path.exists() || std::fs::create_dir_all(&self.base_path).is_ok()
    }

    fn keys(&self) -> ProviderResult<Vec<String>> {
        let _plan = core::plan_list_keys();
        if !self.base_path.exists() {
            return Ok(Vec::new());
        }

        let entries = std::fs::read_dir(&self.base_path).map_err(|error| {
            ProviderError::StorageError(format!("Directory read error: {error}"))
        })?;

        let mut keys = Vec::with_capacity(entries.size_hint().0);
        for entry in entries {
            let entry = entry.map_err(|error| {
                ProviderError::StorageError(format!("Directory entry error: {error}"))
            })?;

            let path = entry.path();
            if path.is_file() {
                if let Some(key) = core::storage_key_from_file_path(&path) {
                    keys.push(key);
                }
            }
        }

        keys.sort();
        Ok(keys)
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod native_tests {
    use super::{
        core, plan_file_storage_path, FileStorageProvider, LocalStorageProvider,
        MockStorageProvider, ProviderError, StorageJsonWriteRequest, StorageProvider,
        StorageProviderExt,
    };
    use serde::{Deserialize, Serialize, Serializer};
    use std::collections::HashMap;

    const STORAGE_KEY: &str = "browser_only";
    const VALID_FILE_KEY: &str = "valid_key";
    const INVALID_FILE_KEY: &str = "bad/key";
    const EMPTY_FILE_KEY: &str = "";
    const RESERVED_FILE_KEY: &str = ".";
    const VALID_JSON_OBJECT: &str = r#"{"value":"stored"}"#;
    const MALFORMED_JSON: &str = "{";
    const EXPECTED_KEY_COUNT: usize = 3;
    const FIXTURE_VERSION: u32 = 7;
    const SERIALIZE_FAILURE_MESSAGE: &str = "intentional serialize failure";

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    struct StoredFixture {
        name: String,
        version: u32,
    }

    struct FailingSerialize;

    impl Serialize for FailingSerialize {
        fn serialize<S>(&self, _serializer: S) -> Result<S::Ok, S::Error>
        where
            S: Serializer,
        {
            Err(serde::ser::Error::custom(SERIALIZE_FAILURE_MESSAGE))
        }
    }

    #[test]
    fn local_storage_provider_reports_unsupported_on_native() {
        let provider = LocalStorageProvider::new();
        let error = provider
            .get_json(STORAGE_KEY)
            .expect_err("native localStorage access must fail");

        assert_storage_error_contains(error, "localStorage not available");
        assert!(!provider.is_available());
    }

    #[test]
    fn local_storage_provider_rejects_invalid_key_before_native_unavailable() {
        let provider = LocalStorageProvider::new();
        let error = provider
            .get_json(INVALID_FILE_KEY)
            .expect_err("invalid key should fail before native availability");

        assert_storage_error_contains(error, "path separators");
    }

    #[test]
    fn mock_storage_keys_are_lexical() {
        let data = HashMap::from([
            ("zeta".to_string(), "1".to_string()),
            ("alpha".to_string(), "2".to_string()),
            ("middle".to_string(), "3".to_string()),
        ]);
        let provider = MockStorageProvider::new().with_initial_data(data);

        let keys = provider.keys().expect("mock keys should list");

        assert_eq!(keys.len(), EXPECTED_KEY_COUNT);
        assert_eq!(
            keys,
            vec![
                "alpha".to_string(),
                "middle".to_string(),
                "zeta".to_string()
            ]
        );
    }

    #[test]
    fn mock_storage_rejects_malformed_json_payloads() {
        let provider = MockStorageProvider::new();
        let error = provider
            .set_json(StorageJsonWriteRequest {
                key: VALID_FILE_KEY,
                json_value: MALFORMED_JSON,
            })
            .expect_err("malformed JSON should fail");

        assert_storage_error_contains(error, "JSON value error");
    }

    #[test]
    fn file_storage_path_plan_uses_valid_key_as_filename() {
        let directory = tempfile::tempdir().expect("temp directory should be created");

        let path = plan_file_storage_path(directory.path(), VALID_FILE_KEY)
            .expect("valid storage key should plan");

        assert_eq!(path, directory.path().join("valid_key.json"));
    }

    #[test]
    fn file_storage_path_plan_rejects_path_shaped_key() {
        let directory = tempfile::tempdir().expect("temp directory should be created");

        let error = plan_file_storage_path(directory.path(), INVALID_FILE_KEY)
            .expect_err("path-shaped key should fail");

        assert_storage_error_contains(error, "path separators");
    }

    #[test]
    fn file_storage_path_plan_rejects_empty_key() {
        let directory = tempfile::tempdir().expect("temp directory should be created");

        let error = plan_file_storage_path(directory.path(), EMPTY_FILE_KEY)
            .expect_err("empty key should fail");

        assert_storage_error_contains(error, "empty");
    }

    #[test]
    fn file_storage_path_plan_rejects_reserved_key() {
        let directory = tempfile::tempdir().expect("temp directory should be created");

        let error = plan_file_storage_path(directory.path(), RESERVED_FILE_KEY)
            .expect_err("reserved key should fail");

        assert_storage_error_contains(error, "reserved");
    }

    #[test]
    fn json_planning_serializes_and_deserializes_typed_values() {
        let expected = fixture();

        let json = core::plan_json_serialize(&expected).expect("fixture should serialize");
        let actual: StoredFixture =
            core::plan_json_deserialize(&json).expect("fixture should deserialize");

        assert_eq!(actual, expected);
    }

    #[test]
    fn json_planning_rejects_malformed_payloads() {
        let error = core::plan_json_deserialize::<StoredFixture>(MALFORMED_JSON)
            .expect_err("malformed JSON should fail");

        assert_storage_error_contains(error, "JSON deserialize error");
    }

    #[test]
    fn json_planning_reports_serialization_failures() {
        let error = core::plan_json_serialize(&FailingSerialize)
            .expect_err("serialization failure should be reported");

        assert_storage_error_contains(error, "JSON serialize error");
    }

    #[test]
    fn file_storage_provider_rejects_path_shaped_key() {
        let directory = tempfile::tempdir().expect("temp directory should be created");
        let provider = FileStorageProvider::new(directory.path());

        let error = provider
            .set_json(StorageJsonWriteRequest {
                key: INVALID_FILE_KEY,
                json_value: VALID_JSON_OBJECT,
            })
            .expect_err("path-shaped key should fail");

        assert_storage_error_contains(error, "path separators");
    }

    #[test]
    fn file_storage_provider_rejects_malformed_json_payloads() {
        let directory = tempfile::tempdir().expect("temp directory should be created");
        let provider = FileStorageProvider::new(directory.path());

        let error = provider
            .set_json(StorageJsonWriteRequest {
                key: VALID_FILE_KEY,
                json_value: MALFORMED_JSON,
            })
            .expect_err("malformed JSON should fail");

        assert_storage_error_contains(error, "JSON value error");
    }

    #[test]
    fn file_storage_provider_roundtrips_json_and_removes_key() {
        let directory = tempfile::tempdir().expect("temp directory should be created");
        let provider = FileStorageProvider::new(directory.path());

        provider
            .set_json(StorageJsonWriteRequest {
                key: VALID_FILE_KEY,
                json_value: VALID_JSON_OBJECT,
            })
            .expect("valid JSON should write");
        let stored = provider
            .get_json(VALID_FILE_KEY)
            .expect("stored JSON should read");
        let keys = provider.keys().expect("file keys should list");
        provider
            .remove(VALID_FILE_KEY)
            .expect("stored JSON should remove");
        let missing = provider
            .get_json(VALID_FILE_KEY)
            .expect("removed JSON should read as missing");

        assert_eq!(stored, Some(VALID_JSON_OBJECT.to_string()));
        assert_eq!(keys, vec![VALID_FILE_KEY.to_string()]);
        assert_eq!(missing, None);
    }

    #[test]
    fn typed_storage_helpers_roundtrip_through_file_provider() {
        let directory = tempfile::tempdir().expect("temp directory should be created");
        let provider = FileStorageProvider::new(directory.path());
        let expected = fixture();

        provider
            .set(VALID_FILE_KEY, &expected)
            .expect("typed fixture should write");
        let actual: Option<StoredFixture> = provider
            .get(VALID_FILE_KEY)
            .expect("typed fixture should read");

        assert_eq!(actual, Some(expected));
    }

    #[test]
    fn typed_storage_helper_reports_malformed_json() {
        let data = HashMap::from([(VALID_FILE_KEY.to_string(), MALFORMED_JSON.to_string())]);
        let provider = MockStorageProvider::new().with_initial_data(data);

        let error = provider
            .get::<StoredFixture>(VALID_FILE_KEY)
            .expect_err("malformed JSON should fail");

        assert_storage_error_contains(error, "JSON deserialize error");
    }

    #[test]
    fn file_storage_provider_reports_directory_creation_errors() {
        let directory = tempfile::tempdir().expect("temp directory should be created");
        let base_file_path = directory.path().join("not-a-directory");
        std::fs::write(&base_file_path, b"occupied").expect("fixture file should write");
        let provider = FileStorageProvider::new(&base_file_path);

        let error = provider
            .set_json(StorageJsonWriteRequest {
                key: VALID_FILE_KEY,
                json_value: VALID_JSON_OBJECT,
            })
            .expect_err("file base path should fail directory creation");

        assert_storage_error_contains(error, "Directory creation error");
    }

    #[test]
    fn file_storage_keys_are_lexical() {
        let directory = tempfile::tempdir().expect("temp directory should be created");
        let root = directory.path();
        std::fs::write(root.join("zeta.json"), br#"{"value":1}"#)
            .expect("zeta fixture should write");
        std::fs::write(root.join("alpha.json"), br#"{"value":2}"#)
            .expect("alpha fixture should write");
        std::fs::write(root.join("middle.json"), br#"{"value":3}"#)
            .expect("middle fixture should write");
        std::fs::write(root.join("ignored.txt"), b"ignored").expect("ignored fixture should write");
        let provider = FileStorageProvider::new(root);

        let keys = provider.keys().expect("file keys should list");

        assert_eq!(keys.len(), EXPECTED_KEY_COUNT);
        assert_eq!(
            keys,
            vec![
                "alpha".to_string(),
                "middle".to_string(),
                "zeta".to_string()
            ]
        );
    }

    fn fixture() -> StoredFixture {
        StoredFixture {
            name: "stored".to_string(),
            version: FIXTURE_VERSION,
        }
    }

    fn assert_storage_error_contains(error: ProviderError, needle: &str) {
        let ProviderError::StorageError(message) = error else {
            panic!("expected storage error");
        };
        assert!(message.contains(needle), "message was {message:?}");
    }
}
