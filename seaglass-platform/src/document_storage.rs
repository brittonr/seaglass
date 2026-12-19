//! Binary document storage for Automerge documents.
//!
//! Imperative shell: stores/retrieves raw bytes using platform-specific
//! mechanisms (localStorage via base64 on WASM, raw files on native).

use crate::PlatformError;

/// Storage keys for each document type.
pub const PROJECT_DOCUMENT_KEY: &str = "project_document";
pub const RULE_DOCUMENT_KEY: &str = "rule_document";
pub const MAPPING_DOCUMENT_KEY: &str = "mapping_document";

/// Store raw bytes for a document.
pub fn store_document(key: &str, bytes: &[u8]) -> Result<(), PlatformError> {
    #[cfg(target_arch = "wasm32")]
    {
        store_document_wasm(key, bytes)
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        store_document_native(key, bytes)
    }
}

/// Retrieve raw bytes for a document.
pub fn retrieve_document(key: &str) -> Result<Option<Vec<u8>>, PlatformError> {
    #[cfg(target_arch = "wasm32")]
    {
        retrieve_document_wasm(key)
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        retrieve_document_native(key)
    }
}

/// Remove a stored document.
pub fn remove_document(key: &str) -> Result<(), PlatformError> {
    #[cfg(target_arch = "wasm32")]
    {
        remove_document_wasm(key)
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        remove_document_native(key)
    }
}

// ---------------------------------------------------------------------------
// WASM: base64 encode/decode in localStorage
// ---------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
fn store_document_wasm(key: &str, bytes: &[u8]) -> Result<(), PlatformError> {
    let encoded = base64_encode(bytes)?;
    let storage_key = format!("sg_doc_{key}");
    crate::storage::StorageService::store_string(crate::StorageWriteRequest {
        key: &storage_key,
        data: &encoded,
    })
}

#[cfg(target_arch = "wasm32")]
fn retrieve_document_wasm(key: &str) -> Result<Option<Vec<u8>>, PlatformError> {
    let storage_key = format!("sg_doc_{key}");
    match crate::storage::StorageService::retrieve_string(&storage_key)? {
        Some(encoded) => Ok(Some(base64_decode(&encoded).map_err(|error| {
            PlatformError::Storage(format!("base64 decode failed for {key}: {error}"))
        })?)),
        None => Ok(None),
    }
}

/// Encode bytes to base64 using the JS `btoa` function.
#[cfg(target_arch = "wasm32")]
fn base64_encode(bytes: &[u8]) -> Result<String, PlatformError> {
    let binary_str: String = bytes.iter().map(|&b| b as char).collect();
    let window =
        web_sys::window().ok_or_else(|| PlatformError::WebApi("no global window".to_string()))?;
    window
        .btoa(&binary_str)
        .map_err(|error| PlatformError::WebApi(format!("btoa failed: {}", js_error_string(&error))))
}

/// Decode base64 string back to bytes using the JS `atob` function.
#[cfg(target_arch = "wasm32")]
fn base64_decode(encoded: &str) -> Result<Vec<u8>, PlatformError> {
    let window =
        web_sys::window().ok_or_else(|| PlatformError::WebApi("no global window".to_string()))?;
    let decoded_str = window.atob(encoded).map_err(|error| {
        PlatformError::WebApi(format!("atob failed: {}", js_error_string(&error)))
    })?;
    Ok(latin1_binary_bytes(&decoded_str))
}

/// `atob` returns one Latin-1 code point per byte; UTF-8 `str::bytes` expands
/// values above 127 and corrupts the Automerge document header.
#[cfg(any(target_arch = "wasm32", test))]
fn latin1_binary_bytes(decoded: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(decoded.len());
    for character in decoded.chars() {
        debug_assert!(character <= '\u{00ff}');
        bytes.push(character as u8);
    }
    bytes
}

#[cfg(target_arch = "wasm32")]
fn js_error_string(error: &wasm_bindgen::JsValue) -> String {
    error.as_string().unwrap_or_else(|| format!("{error:?}"))
}

#[cfg(target_arch = "wasm32")]
fn remove_document_wasm(key: &str) -> Result<(), PlatformError> {
    let storage_key = format!("sg_doc_{key}");
    crate::storage::StorageService::remove(&storage_key)
}

// ---------------------------------------------------------------------------
// Native: raw bytes to file
// ---------------------------------------------------------------------------

#[cfg(not(target_arch = "wasm32"))]
fn store_document_native(key: &str, bytes: &[u8]) -> Result<(), PlatformError> {
    use std::fs;

    let storage_dir = get_document_dir();
    let file_path = document_file_path(&storage_dir, key)?;
    fs::create_dir_all(&storage_dir)?;
    crate::atomic_write::write_atomic(&file_path, bytes)?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn retrieve_document_native(key: &str) -> Result<Option<Vec<u8>>, PlatformError> {
    use std::fs;

    let file_path = document_file_path(&get_document_dir(), key)?;
    match fs::read(&file_path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(PlatformError::from(e)),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn remove_document_native(key: &str) -> Result<(), PlatformError> {
    use std::fs;

    let file_path = document_file_path(&get_document_dir(), key)?;
    match fs::remove_file(&file_path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(PlatformError::from(e)),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn document_file_path(
    storage_dir: &std::path::Path,
    key: &str,
) -> Result<std::path::PathBuf, PlatformError> {
    let key = validate_document_storage_key(key)?;
    Ok(storage_dir.join(format!("{key}.sg")))
}

#[cfg(not(target_arch = "wasm32"))]
fn validate_document_storage_key(key: &str) -> Result<&str, PlatformError> {
    let is_safe = !key.is_empty()
        && key != "."
        && key != ".."
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'));

    if is_safe {
        Ok(key)
    } else {
        Err(PlatformError::Storage(format!(
            "invalid document storage key: {key:?}"
        )))
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "native document-storage shell resolves the operator home directory before filesystem I/O"
    )
)]
fn get_document_dir() -> std::path::PathBuf {
    use std::env;

    if let Ok(home) = env::var("HOME") {
        std::path::PathBuf::from(home)
            .join(".config")
            .join("seaglass")
            .join("documents")
    } else if let Ok(app_data) = env::var("APPDATA") {
        std::path::PathBuf::from(app_data)
            .join("seaglass")
            .join("documents")
    } else {
        std::path::PathBuf::from(".seaglass").join("documents")
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::{
        document_file_path, latin1_binary_bytes, remove_document, retrieve_document,
        store_document, validate_document_storage_key,
    };
    use crate::PlatformError;
    use std::sync::{Mutex, MutexGuard};

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    struct EnvGuard {
        _lock: MutexGuard<'static, ()>,
        home: Option<String>,
        app_data: Option<String>,
    }

    impl EnvGuard {
        fn set_home(home: &std::path::Path) -> Self {
            let lock = ENV_LOCK
                .lock()
                .expect("environment lock should be available");
            let home_value = std::env::var("HOME").ok();
            let app_data_value = std::env::var("APPDATA").ok();
            std::env::set_var("HOME", home);
            std::env::remove_var("APPDATA");
            Self {
                _lock: lock,
                home: home_value,
                app_data: app_data_value,
            }
        }
    }

    impl Drop for EnvGuard {
        fn drop(&mut self) {
            match &self.home {
                Some(value) => std::env::set_var("HOME", value),
                None => std::env::remove_var("HOME"),
            }
            match &self.app_data {
                Some(value) => std::env::set_var("APPDATA", value),
                None => std::env::remove_var("APPDATA"),
            }
        }
    }

    #[test]
    fn valid_document_key_maps_under_storage_dir() {
        let storage_dir = std::path::Path::new("/tmp/seaglass-documents");
        let path = document_file_path(storage_dir, "project_document")
            .expect("valid key should produce a document path");

        assert_eq!(path, storage_dir.join("project_document.sg"));
    }

    #[test]
    fn invalid_document_keys_are_rejected() {
        for key in [
            "",
            ".",
            "..",
            "../project",
            "nested/project",
            "nested\\project",
            "/tmp/project",
            "C:project",
            "project.document",
        ] {
            let error =
                validate_document_storage_key(key).expect_err("invalid key should fail closed");
            assert!(
                matches!(error, PlatformError::Storage(ref message) if message.contains("invalid document storage key")),
                "unexpected error for {key:?}: {error}"
            );
        }
    }

    #[test]
    fn browser_binary_string_restores_automerge_magic_and_high_bytes() {
        assert_eq!(
            latin1_binary_bytes("\u{85}oJ\u{83}\u{00}\u{ff}"),
            [0x85, 0x6f, 0x4a, 0x83, 0x00, 0xff],
        );
    }

    #[test]
    fn public_operations_reject_traversal_keys_without_touching_outside_path() {
        let temp_dir = tempfile::tempdir().expect("temp dir should be available");
        let _env = EnvGuard::set_home(temp_dir.path());
        let outside_dir = temp_dir.path().join(".config").join("seaglass");
        std::fs::create_dir_all(&outside_dir).expect("outside dir should be writable");
        let outside_file = outside_dir.join("outside.sg");
        std::fs::write(&outside_file, b"sentinel").expect("sentinel should be writable");

        let store_error = store_document("../outside", b"replacement")
            .expect_err("store must reject traversal key");
        let retrieve_error =
            retrieve_document("../outside").expect_err("retrieve must reject traversal key");
        let remove_error =
            remove_document("../outside").expect_err("remove must reject traversal key");

        for error in [store_error, retrieve_error, remove_error] {
            assert!(
                matches!(error, PlatformError::Storage(ref message) if message.contains("invalid document storage key")),
                "unexpected error: {error}"
            );
        }
        assert_eq!(
            std::fs::read(&outside_file).expect("sentinel should remain readable"),
            b"sentinel"
        );
    }
}
