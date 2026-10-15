//! Narrow platform seams for browser-backed web services.
//!
//! Traits in this module keep service logic testable without constructing a
//! browser. WASM implementations are thin shell adapters around `browser_shell`
//! and `web_sys`; tests use in-memory or failing adapters.

pub use seaglass_platform::ClipboardTextWriter;
use seaglass_platform::{download::DownloadService, PlatformError};
#[cfg(any(test, target_arch = "wasm32"))]
use seaglass_types::common_errors::ServiceError;
use seaglass_validation_io::file_download::{
    FileDownloadError as ValidationFileDownloadError, FileDownloadService,
};
#[cfg(any(test, target_arch = "wasm32"))]
use serde::de::DeserializeOwned;
#[cfg(any(test, target_arch = "wasm32"))]
use serde::Serialize;

/// JSON key-value storage capability.
#[cfg(any(test, target_arch = "wasm32"))]
pub trait JsonKeyValueStorage {
    fn set_json(&self, key: &str, json: &str) -> Result<(), ServiceError>;
    fn get_json(&self, key: &str) -> Result<Option<String>, ServiceError>;
    fn remove_key(&self, key: &str) -> Result<(), ServiceError>;
    fn clear(&self) -> Result<(), ServiceError>;
}

/// Theme DOM + preference capability.
#[cfg(any(test, target_arch = "wasm32"))]
pub trait ThemeDomAccess {
    fn body_theme_css(&self) -> Option<String>;
    fn set_body_theme_css(&self, css_value: &str) -> Result<(), String>;
    fn set_root_theme_css(&self, css_value: Option<&str>) -> Result<(), String>;
    fn persist_preferred_theme(&self, css_value: &str) -> Result<(), String>;
}

/// Web-owned error type for browser download failures.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum DownloadError {
    #[error("Failed to create blob: {0}")]
    BlobCreation(String),
    #[error("Browser API not available")]
    BrowserApiUnavailable,
    #[error("File system error: {0}")]
    FileSystemError(String),
}

impl From<ValidationFileDownloadError> for DownloadError {
    fn from(error: ValidationFileDownloadError) -> Self {
        match error {
            ValidationFileDownloadError::BlobCreation(message) => Self::BlobCreation(message),
            ValidationFileDownloadError::BrowserApiUnavailable => Self::BrowserApiUnavailable,
            ValidationFileDownloadError::FileSystemError(message) => Self::FileSystemError(message),
        }
    }
}

impl DownloadError {
    fn from_platform_error(error: PlatformError) -> Self {
        match error {
            PlatformError::WebApi(message) if is_blob_or_object_url_failure(&message) => {
                Self::BlobCreation(message)
            }
            PlatformError::WebApi(_) => Self::BrowserApiUnavailable,
            PlatformError::FileIo(message)
            | PlatformError::NotFound(message)
            | PlatformError::PermissionDenied(message) => Self::FileSystemError(message),
            other => Self::FileSystemError(other.to_string()),
        }
    }
}

fn is_blob_or_object_url_failure(message: &str) -> bool {
    let lower_message = message.to_ascii_lowercase();
    lower_message.contains("blob") || lower_message.contains("object url")
}

/// Download capability for textual browser exports.
pub trait DownloadSink {
    fn download_csv(&self, content: &str, filename: &str) -> Result<(), DownloadError>;
    fn download_nickel(&self, content: &str, filename: &str) -> Result<(), DownloadError>;
    fn download_text(&self, content: &str, filename: &str) -> Result<(), DownloadError>;
}

/// Download capability for binary browser exports.
pub trait BinaryDownloadSink {
    fn download_bytes(&self, content: &[u8], filename: &str) -> Result<(), DownloadError>;
}

/// Window viewport read capability.
#[cfg(test)]
pub trait ViewportProvider {
    fn dimensions(&self) -> (f32, f32);
}

/// Browser file-read budget capability.
#[cfg(test)]
pub trait BrowserTextFileBudget {
    fn is_within_budget(&self, file_size_bytes: f64) -> bool;
    fn too_large_message(&self, file_name: &str, file_size_bytes: f64) -> String;
}

#[cfg(any(test, target_arch = "wasm32"))]
pub fn set_serialized<T: Serialize>(
    storage: &impl JsonKeyValueStorage,
    key: &str,
    value: &T,
) -> Result<(), ServiceError> {
    let json = serde_json::to_string(value).map_err(|error| {
        ServiceError::InitializationFailed(format!("Serialization error: {error}"))
    })?;
    storage.set_json(key, &json)
}

#[cfg(any(test, target_arch = "wasm32"))]
pub fn get_deserialized<T: DeserializeOwned>(
    storage: &impl JsonKeyValueStorage,
    key: &str,
) -> Result<Option<T>, ServiceError> {
    let Some(json) = storage.get_json(key)? else {
        return Ok(None);
    };

    serde_json::from_str(&json).map(Some).map_err(|error| {
        ServiceError::InitializationFailed(format!("Deserialization error: {error}"))
    })
}

#[cfg(any(test, target_arch = "wasm32"))]
pub fn apply_theme_with_platform(
    platform: &impl ThemeDomAccess,
    css_value: &str,
) -> Result<(), String> {
    platform.set_body_theme_css(css_value)?;
    platform.persist_preferred_theme(css_value)
}

#[cfg(any(test, target_arch = "wasm32"))]
pub fn set_root_theme_with_platform(
    platform: &impl ThemeDomAccess,
    attr_value: Option<&str>,
) -> Result<(), String> {
    platform.set_root_theme_css(attr_value)
}

pub fn download_csv_with(
    sink: &impl DownloadSink,
    content: &str,
    filename: &str,
) -> Result<(), DownloadError> {
    sink.download_csv(content, filename)
}

pub fn download_nickel_with(
    sink: &impl DownloadSink,
    content: &str,
    filename: &str,
) -> Result<(), DownloadError> {
    sink.download_nickel(content, filename)
}

pub fn download_text_with(
    sink: &impl DownloadSink,
    content: &str,
    filename: &str,
) -> Result<(), DownloadError> {
    sink.download_text(content, filename)
}

pub fn download_bytes_with(
    sink: &impl BinaryDownloadSink,
    content: &[u8],
    filename: &str,
) -> Result<(), DownloadError> {
    sink.download_bytes(content, filename)
}

#[cfg(target_arch = "wasm32")]
pub struct BrowserLocalStorage;

#[cfg(target_arch = "wasm32")]
impl JsonKeyValueStorage for BrowserLocalStorage {
    fn set_json(&self, key: &str, json: &str) -> Result<(), ServiceError> {
        let storage = crate::services::browser_shell::local_storage_from_window()
            .map_err(|message| ServiceError::Unavailable(message.to_string()))?;
        crate::services::browser_shell::set_storage_json(&storage, key, json)
            .map_err(|message| ServiceError::Unavailable(message.to_string()))
    }

    fn get_json(&self, key: &str) -> Result<Option<String>, ServiceError> {
        let storage = crate::services::browser_shell::local_storage_from_window()
            .map_err(|message| ServiceError::Unavailable(message.to_string()))?;
        crate::services::browser_shell::get_storage_json(&storage, key)
            .map_err(|message| ServiceError::Unavailable(message.to_string()))
    }

    fn remove_key(&self, key: &str) -> Result<(), ServiceError> {
        let storage = crate::services::browser_shell::local_storage_from_window()
            .map_err(|message| ServiceError::Unavailable(message.to_string()))?;
        crate::services::browser_shell::remove_storage_key(&storage, key)
            .map_err(|message| ServiceError::Unavailable(message.to_string()))
    }

    fn clear(&self) -> Result<(), ServiceError> {
        let storage = crate::services::browser_shell::local_storage_from_window()
            .map_err(|message| ServiceError::Unavailable(message.to_string()))?;
        crate::services::browser_shell::clear_storage(&storage)
            .map_err(|message| ServiceError::Unavailable(message.to_string()))
    }
}

#[cfg(target_arch = "wasm32")]
pub struct BrowserClipboard;

#[cfg(target_arch = "wasm32")]
impl ClipboardTextWriter for BrowserClipboard {
    fn dispatch_write_text(&self, content: &str) -> Result<(), PlatformError> {
        use wasm_bindgen_futures::spawn_local;

        let Some(window) = web_sys::window() else {
            return Err(PlatformError::WebApi(
                "Clipboard unavailable: no browser window".to_string(),
            ));
        };
        let clipboard = window.navigator().clipboard();
        let content = content.to_string();
        spawn_local(async move {
            if let Err(error) =
                crate::services::browser_shell::write_text_with_clipboard(&clipboard, &content)
                    .await
            {
                tracing::warn!("Failed to copy to clipboard: {:?}", error);
            } else {
                tracing::debug!("Successfully copied to clipboard");
            }
        });
        Ok(())
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub struct UnavailableClipboard;

#[cfg(not(target_arch = "wasm32"))]
impl ClipboardTextWriter for UnavailableClipboard {
    fn dispatch_write_text(&self, _content: &str) -> Result<(), PlatformError> {
        Err(PlatformError::UnsupportedPlatform(
            "Clipboard not available in native mode".to_string(),
        ))
    }
}

#[cfg(target_arch = "wasm32")]
pub struct BrowserThemeDom;

#[cfg(target_arch = "wasm32")]
impl ThemeDomAccess for BrowserThemeDom {
    fn body_theme_css(&self) -> Option<String> {
        web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.body())
            .and_then(|body| body.get_attribute("data-theme"))
    }

    fn set_body_theme_css(&self, css_value: &str) -> Result<(), String> {
        let body = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.body())
            .ok_or_else(|| "Failed to find document body".to_string())?;
        body.set_attribute("data-theme", css_value)
            .map_err(|error| format!("Failed to set body data-theme attribute: {error:?}"))
    }

    fn set_root_theme_css(&self, css_value: Option<&str>) -> Result<(), String> {
        let element = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.document_element())
            .ok_or_else(|| "Failed to find document root element".to_string())?;
        crate::services::browser_shell::set_data_theme_attribute(&element, css_value)
            .map_err(|error| format!("Failed to update root data-theme attribute: {error:?}"))
    }

    fn persist_preferred_theme(&self, css_value: &str) -> Result<(), String> {
        let storage = crate::services::browser_shell::local_storage_from_window()
            .map_err(ToString::to_string)?;
        storage
            .set_item("preferred-theme", css_value)
            .map_err(|error| format!("Failed to persist preferred theme: {error:?}"))
    }
}

pub struct BrowserDownloadSink;

impl DownloadSink for BrowserDownloadSink {
    fn download_csv(&self, content: &str, filename: &str) -> Result<(), DownloadError> {
        FileDownloadService::download_csv_content(content, filename).map_err(DownloadError::from)
    }

    fn download_nickel(&self, content: &str, filename: &str) -> Result<(), DownloadError> {
        FileDownloadService::download_nickel_content(content, filename).map_err(DownloadError::from)
    }

    fn download_text(&self, content: &str, filename: &str) -> Result<(), DownloadError> {
        FileDownloadService::download_text_content(content, filename).map_err(DownloadError::from)
    }
}

impl BinaryDownloadSink for BrowserDownloadSink {
    fn download_bytes(&self, content: &[u8], filename: &str) -> Result<(), DownloadError> {
        DownloadService::download_file(filename, content)
            .map_err(DownloadError::from_platform_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    const STORAGE_KEY: &str = "service:key";
    const STORAGE_VALUE: u32 = 7;
    const THEME_CSS: &str = "dark-terminal";
    const ROOT_THEME_CSS: &str = "retro-terminal";
    const FILE_NAME: &str = "report.csv";
    const FILE_CONTENT: &str = "a,b\n1,2";
    const BINARY_FILE_CONTENT: &[u8] = b"sg-binary";
    const PLATFORM_BLOB_ERROR: &str = "Failed to create blob";
    const PLATFORM_WINDOW_ERROR: &str = "No window object";
    const FILE_SIZE_BYTES: f64 = 1024.0;
    const FILE_SIZE_OVER_LIMIT_BYTES: f64 = 1025.0;
    const FILE_BUDGET_BYTES: u64 = 1024;
    const VIEWPORT_WIDTH: f32 = 800.0;
    const VIEWPORT_HEIGHT: f32 = 600.0;

    #[derive(Default)]
    struct MemoryStorage {
        values: RefCell<HashMap<String, String>>,
    }

    impl JsonKeyValueStorage for MemoryStorage {
        fn set_json(&self, key: &str, json: &str) -> Result<(), ServiceError> {
            self.values
                .borrow_mut()
                .insert(key.to_string(), json.to_string());
            Ok(())
        }

        fn get_json(&self, key: &str) -> Result<Option<String>, ServiceError> {
            Ok(self.values.borrow().get(key).cloned())
        }

        fn remove_key(&self, key: &str) -> Result<(), ServiceError> {
            self.values.borrow_mut().remove(key);
            Ok(())
        }

        fn clear(&self) -> Result<(), ServiceError> {
            self.values.borrow_mut().clear();
            Ok(())
        }
    }

    struct FailingStorage;

    impl JsonKeyValueStorage for FailingStorage {
        fn set_json(&self, _key: &str, _json: &str) -> Result<(), ServiceError> {
            Err(ServiceError::Unavailable("storage failed".to_string()))
        }

        fn get_json(&self, _key: &str) -> Result<Option<String>, ServiceError> {
            Err(ServiceError::Unavailable("storage failed".to_string()))
        }

        fn remove_key(&self, _key: &str) -> Result<(), ServiceError> {
            Err(ServiceError::Unavailable("storage failed".to_string()))
        }

        fn clear(&self) -> Result<(), ServiceError> {
            Err(ServiceError::Unavailable("storage failed".to_string()))
        }
    }

    #[test]
    fn json_storage_adapter_round_trips_serialized_values() {
        let storage = MemoryStorage::default();

        set_serialized(&storage, STORAGE_KEY, &STORAGE_VALUE).expect("set should succeed");
        let loaded: Option<u32> =
            get_deserialized(&storage, STORAGE_KEY).expect("get should succeed");
        JsonKeyValueStorage::remove_key(&storage, STORAGE_KEY).expect("remove should succeed");
        let removed: Option<u32> =
            get_deserialized(&storage, STORAGE_KEY).expect("removed get should succeed");
        set_serialized(&storage, STORAGE_KEY, &STORAGE_VALUE).expect("reset should succeed");
        JsonKeyValueStorage::clear(&storage).expect("clear should succeed");
        let cleared: Option<u32> =
            get_deserialized(&storage, STORAGE_KEY).expect("cleared get should succeed");

        assert_eq!(loaded, Some(STORAGE_VALUE));
        assert_eq!(removed, None);
        assert_eq!(cleared, None);
    }

    #[test]
    fn json_storage_adapter_surfaces_failures() {
        let storage = FailingStorage;

        let error = set_serialized(&storage, STORAGE_KEY, &STORAGE_VALUE)
            .expect_err("failing storage should fail");

        assert!(matches!(error, ServiceError::Unavailable(_)));
    }

    #[derive(Default)]
    struct FakeThemeDom {
        body: RefCell<Option<String>>,
        root: RefCell<Option<String>>,
        persisted: RefCell<Option<String>>,
        fail: bool,
    }

    impl ThemeDomAccess for FakeThemeDom {
        fn body_theme_css(&self) -> Option<String> {
            self.body.borrow().clone()
        }

        fn set_body_theme_css(&self, css_value: &str) -> Result<(), String> {
            if self.fail {
                return Err("body failed".to_string());
            }
            self.body.borrow_mut().replace(css_value.to_string());
            Ok(())
        }

        fn set_root_theme_css(&self, css_value: Option<&str>) -> Result<(), String> {
            if self.fail {
                return Err("root failed".to_string());
            }
            *self.root.borrow_mut() = css_value.map(ToString::to_string);
            Ok(())
        }

        fn persist_preferred_theme(&self, css_value: &str) -> Result<(), String> {
            if self.fail {
                return Err("persist failed".to_string());
            }
            self.persisted.borrow_mut().replace(css_value.to_string());
            Ok(())
        }
    }

    #[test]
    fn theme_dom_adapter_applies_and_persists_theme() {
        let dom = FakeThemeDom::default();

        apply_theme_with_platform(&dom, THEME_CSS).expect("theme apply should succeed");
        set_root_theme_with_platform(&dom, Some(ROOT_THEME_CSS))
            .expect("root theme should succeed");

        assert_eq!(dom.body_theme_css().as_deref(), Some(THEME_CSS));
        assert_eq!(dom.persisted.borrow().as_deref(), Some(THEME_CSS));
        assert_eq!(dom.root.borrow().as_deref(), Some(ROOT_THEME_CSS));
    }

    #[test]
    fn theme_dom_adapter_surfaces_failures() {
        let dom = FakeThemeDom {
            fail: true,
            ..FakeThemeDom::default()
        };

        let error = apply_theme_with_platform(&dom, THEME_CSS)
            .expect_err("failing theme adapter should fail");

        assert!(error.contains("body failed"));
    }

    #[derive(Default)]
    struct FakeClipboard {
        last: RefCell<Option<String>>,
        fail: bool,
    }

    impl ClipboardTextWriter for FakeClipboard {
        fn dispatch_write_text(&self, content: &str) -> Result<(), PlatformError> {
            if self.fail {
                return Err(PlatformError::UnsupportedPlatform(
                    "clipboard failed".to_string(),
                ));
            }
            self.last.borrow_mut().replace(content.to_string());
            Ok(())
        }
    }

    #[test]
    fn clipboard_adapter_dispatches_text() {
        let clipboard = FakeClipboard::default();

        clipboard
            .dispatch_write_text("copy me")
            .expect("clipboard should accept text");

        assert_eq!(clipboard.last.borrow().as_deref(), Some("copy me"));
    }

    #[test]
    fn clipboard_adapter_surfaces_unavailable_writer() {
        let clipboard = FakeClipboard {
            fail: true,
            ..FakeClipboard::default()
        };

        let error = clipboard
            .dispatch_write_text("copy me")
            .expect_err("failing clipboard should fail");

        assert!(matches!(error, PlatformError::UnsupportedPlatform(_)));
    }

    #[test]
    fn download_error_maps_validation_owner_error() {
        let error = DownloadError::from(ValidationFileDownloadError::BrowserApiUnavailable);

        assert_eq!(error, DownloadError::BrowserApiUnavailable);
    }

    #[test]
    fn download_error_maps_platform_blob_failure() {
        let error = DownloadError::from_platform_error(PlatformError::WebApi(
            PLATFORM_BLOB_ERROR.to_string(),
        ));

        assert!(matches!(
            error,
            DownloadError::BlobCreation(message) if message == PLATFORM_BLOB_ERROR
        ));
    }

    #[test]
    fn download_error_maps_platform_window_failure() {
        let error = DownloadError::from_platform_error(PlatformError::WebApi(
            PLATFORM_WINDOW_ERROR.to_string(),
        ));

        assert_eq!(error, DownloadError::BrowserApiUnavailable);
    }

    #[derive(Default)]
    struct FakeDownloadSink {
        csv: RefCell<Option<(String, String)>>,
        bytes: RefCell<Option<(String, Vec<u8>)>>,
        fail: bool,
    }

    impl DownloadSink for FakeDownloadSink {
        fn download_csv(&self, content: &str, filename: &str) -> Result<(), DownloadError> {
            if self.fail {
                return Err(DownloadError::FileSystemError(
                    "download failed".to_string(),
                ));
            }
            self.csv
                .borrow_mut()
                .replace((filename.to_string(), content.to_string()));
            Ok(())
        }

        fn download_nickel(&self, content: &str, filename: &str) -> Result<(), DownloadError> {
            self.download_csv(content, filename)
        }

        fn download_text(&self, content: &str, filename: &str) -> Result<(), DownloadError> {
            self.download_csv(content, filename)
        }
    }

    impl BinaryDownloadSink for FakeDownloadSink {
        fn download_bytes(&self, content: &[u8], filename: &str) -> Result<(), DownloadError> {
            if self.fail {
                return Err(DownloadError::FileSystemError(
                    "download failed".to_string(),
                ));
            }
            self.bytes
                .borrow_mut()
                .replace((filename.to_string(), content.to_vec()));
            Ok(())
        }
    }

    #[test]
    fn download_adapter_receives_text_payloads() {
        let sink = FakeDownloadSink::default();

        download_csv_with(&sink, FILE_CONTENT, FILE_NAME).expect("download should succeed");

        assert_eq!(
            sink.csv.borrow().as_ref(),
            Some(&(FILE_NAME.to_string(), FILE_CONTENT.to_string()))
        );
    }

    #[test]
    fn download_adapter_receives_binary_payloads() {
        let sink = FakeDownloadSink::default();

        download_bytes_with(&sink, BINARY_FILE_CONTENT, FILE_NAME)
            .expect("download should succeed");

        assert_eq!(
            sink.bytes.borrow().as_ref(),
            Some(&(FILE_NAME.to_string(), BINARY_FILE_CONTENT.to_vec()))
        );
    }

    #[test]
    fn download_adapter_surfaces_failures() {
        let sink = FakeDownloadSink {
            fail: true,
            ..FakeDownloadSink::default()
        };

        let error = download_text_with(&sink, FILE_CONTENT, FILE_NAME)
            .expect_err("failing download should fail");

        assert!(matches!(error, DownloadError::FileSystemError(_)));
    }

    struct FixedViewport;

    impl ViewportProvider for FixedViewport {
        fn dimensions(&self) -> (f32, f32) {
            (VIEWPORT_WIDTH, VIEWPORT_HEIGHT)
        }
    }

    #[test]
    fn viewport_provider_can_be_faked_without_window() {
        assert_eq!(
            FixedViewport.dimensions(),
            (VIEWPORT_WIDTH, VIEWPORT_HEIGHT)
        );
    }

    struct FixedBudget;

    impl BrowserTextFileBudget for FixedBudget {
        fn is_within_budget(&self, file_size_bytes: f64) -> bool {
            crate::services::wasm_file_reader::is_within_browser_import_budget(
                file_size_bytes,
                FILE_BUDGET_BYTES,
            )
        }

        fn too_large_message(&self, file_name: &str, file_size_bytes: f64) -> String {
            crate::services::wasm_file_reader::browser_import_size_error(
                file_name,
                file_size_bytes,
                FILE_BUDGET_BYTES,
            )
        }
    }

    #[test]
    fn file_read_budget_can_be_faked_without_file_reader() {
        let budget = FixedBudget;

        assert!(budget.is_within_budget(FILE_SIZE_BYTES));
        assert!(!budget.is_within_budget(FILE_SIZE_OVER_LIMIT_BYTES));
        assert!(budget
            .too_large_message(FILE_NAME, FILE_SIZE_OVER_LIMIT_BYTES)
            .contains(FILE_NAME));
    }
}
