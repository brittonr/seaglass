//! Native platform implementations
//!
//! Provides desktop-specific implementations for file operations, storage, and memory management

pub(crate) mod download_ops;
mod file_ops;
mod memory_ops;
mod path_ops;
mod storage_ops;

use crate::{
    traits::{
        FileInfo, FileOperations, MemoryOperations, PlatformAdapter, StorageInfo,
        StorageOperations, StorageWriteRequest,
    },
    PlatformError,
};
use std::path::Path;

pub use memory_ops::NATIVE_MEMORY_LIMIT;

/// Native-specific platform adapter
pub struct NativeAdapter {
    memory_limit_bytes: u64,
}

impl NativeAdapter {
    pub fn new() -> Self {
        Self {
            memory_limit_bytes: NATIVE_MEMORY_LIMIT,
        }
    }

    #[allow(dead_code)]
    pub fn with_memory_limit(mut self, limit_bytes: u64) -> Self {
        self.memory_limit_bytes = limit_bytes;
        self
    }
}

impl Default for NativeAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl FileOperations for NativeAdapter {
    fn save_file(&self, filename: &str, content: &[u8]) -> Result<(), PlatformError> {
        file_ops::save_file(filename, content)
    }

    fn load_file(&self, path: &str) -> Result<Vec<u8>, PlatformError> {
        file_ops::load_file(path)
    }

    fn file_exists(&self, path: &str) -> bool {
        file_ops::file_exists(path)
    }

    fn get_file_info(&self, path: &str) -> Result<FileInfo, PlatformError> {
        file_ops::file_info(path)
    }
}

impl StorageOperations for NativeAdapter {
    fn store_data_json(&self, request: StorageWriteRequest<'_>) -> Result<(), PlatformError> {
        storage_ops::store_data_json(storage_ops::StoreJsonRequest {
            key: request.key,
            data: request.data,
        })
    }

    fn retrieve_data_json(&self, key: &str) -> Result<Option<String>, PlatformError> {
        storage_ops::retrieve_data_json(key)
    }

    fn remove_data(&self, key: &str) -> Result<(), PlatformError> {
        storage_ops::remove_data(key)
    }

    fn has_data(&self, key: &str) -> bool {
        storage_ops::has_data(key)
    }

    fn list_keys(&self) -> Result<Vec<String>, PlatformError> {
        storage_ops::list_keys()
    }

    fn clear_all(&self) -> Result<(), PlatformError> {
        storage_ops::clear_all()
    }

    fn get_storage_info(&self) -> Result<StorageInfo, PlatformError> {
        storage_ops::storage_info()
    }
}

impl MemoryOperations for NativeAdapter {
    fn get_memory_limit(&self) -> u64 {
        self.memory_limit_bytes
    }

    fn get_memory_usage(&self) -> Option<usize> {
        memory_ops::get_memory_usage()
    }

    fn is_memory_pressure(&self) -> bool {
        memory_ops::is_memory_pressure(self.memory_limit_bytes, self.get_memory_usage())
    }

    fn suggest_cleanup(&self) -> Vec<String> {
        memory_ops::suggest_cleanup(self.is_memory_pressure(), self.get_storage_info())
    }
}

impl PlatformAdapter for NativeAdapter {
    // No associated types needed anymore
}

/// Utility functions for native-specific operations
#[allow(dead_code)]
pub mod utils {
    use std::env;

    /// Get system information
    pub fn get_system_info() -> SystemInfo {
        SystemInfo {
            os: get_os_name(),
            arch: get_arch(),
            available_memory: get_total_memory(),
            cpu_count: get_cpu_count(),
            temp_dir: get_temp_dir(),
        }
    }

    /// Get operating system name
    fn get_os_name() -> String {
        env::consts::OS.to_string()
    }

    /// Get system architecture
    fn get_arch() -> String {
        env::consts::ARCH.to_string()
    }

    /// Get total system memory
    fn get_total_memory() -> Option<usize> {
        // Architectural boundary: native target not actively shipped — platform memory APIs not integrated
        None
    }

    /// Get number of CPU cores
    fn get_cpu_count() -> usize {
        // For native platform, return a reasonable default
        // since num_cpus is not available in our dependencies
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
    }

    /// Get temporary directory
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambient_env,
            reason = "native platform shell reports the host temporary directory as system metadata"
        )
    )]
    fn get_temp_dir() -> String {
        env::temp_dir().to_string_lossy().to_string()
    }

    /// Check if running with elevated privileges
    pub fn is_elevated() -> bool {
        // This would require platform-specific checks
        false
    }

    /// Get home directory
    pub fn get_home_dir() -> Option<std::path::PathBuf> {
        dirs::home_dir()
    }

    /// Get application data directory
    pub fn get_app_data_dir() -> Option<std::path::PathBuf> {
        dirs::data_dir().map(|p| p.join("seaglass"))
    }

    /// Get configuration directory
    pub fn get_config_dir() -> Option<std::path::PathBuf> {
        dirs::config_dir().map(|p| p.join("seaglass"))
    }

    /// System information structure
    #[derive(Debug, Clone)]
    pub struct SystemInfo {
        pub os: String,
        pub arch: String,
        pub available_memory: Option<usize>,
        pub cpu_count: usize,
        pub temp_dir: String,
    }
}

/// File system utilities
#[allow(dead_code)]
pub mod fs_utils {
    use super::*;
    use std::fs;

    const DIRECTORY_STACK_INITIAL_CAPACITY: usize = 16;
    const MAX_DIRECTORY_WALK_ITERATIONS: u32 = 1_000_000;
    const COPY_BUFFER_SIZE_BYTES: usize = 8_192;
    const EXTRA_COPY_CHUNKS: u64 = 2;

    /// Get directory size iteratively using an explicit stack.
    pub fn get_dir_size(path: &Path) -> Result<u64, PlatformError> {
        debug_assert!(DIRECTORY_STACK_INITIAL_CAPACITY > 0);
        debug_assert!(MAX_DIRECTORY_WALK_ITERATIONS > 0);
        if DIRECTORY_STACK_INITIAL_CAPACITY == 0 || MAX_DIRECTORY_WALK_ITERATIONS == 0 {
            return Err(PlatformError::FileIo(
                "invalid directory walk configuration".to_string(),
            ));
        }

        let mut total_size_bytes = 0u64;
        let mut stack = Vec::with_capacity(DIRECTORY_STACK_INITIAL_CAPACITY);

        if path.is_dir() {
            stack.push(path.to_path_buf());
        } else {
            let metadata = fs::metadata(path)?;
            return Ok(metadata.len());
        }

        // Bound iterations to prevent runaway traversal
        for _ in 0..MAX_DIRECTORY_WALK_ITERATIONS {
            let Some(dir) = stack.pop() else {
                break;
            };
            for entry in fs::read_dir(&dir)? {
                let entry = entry?;
                let entry_path = entry.path();

                if entry_path.is_dir() {
                    stack.push(entry_path);
                } else {
                    let metadata = entry.metadata()?;
                    total_size_bytes = total_size_bytes.saturating_add(metadata.len());
                }
            }
        }

        Ok(total_size_bytes)
    }

    /// Get available disk space for the filesystem containing `path`.
    ///
    /// Uses `statvfs` on Unix systems. Returns the number of bytes available
    /// to unprivileged users (f_bavail * f_frsize).
    pub fn get_available_space(path: &Path) -> Result<u64, PlatformError> {
        disk_available_bytes(path)
    }

    /// Ensure directory exists
    pub fn ensure_dir_exists(path: &Path) -> Result<(), PlatformError> {
        if !path.exists() {
            fs::create_dir_all(path)?;
        }
        Ok(())
    }

    /// Copy file with progress (for large files)
    pub fn copy_file_with_progress<F>(
        from: &Path,
        to: &Path,
        progress_callback: F,
    ) -> Result<(), PlatformError>
    where
        F: Fn(u64, u64),
    {
        use std::io::{Read, Write};

        debug_assert!(COPY_BUFFER_SIZE_BYTES > 0);
        debug_assert!(!from.as_os_str().is_empty());
        let mut source = fs::File::open(from)?;
        let mut dest = fs::File::create(to)?;

        let total_size_bytes = source.metadata()?.len();
        let mut copied_bytes = 0u64;
        let mut buffer = [0u8; COPY_BUFFER_SIZE_BYTES];
        // Bound iterations: total_size / buffer_size + slack to cover partial chunks.
        let buffer_size_bytes = COPY_BUFFER_SIZE_BYTES as u64;
        if buffer_size_bytes == 0 {
            return Err(PlatformError::FileIo(
                "invalid file copy buffer configuration".to_string(),
            ));
        }
        debug_assert!(buffer_size_bytes > 0);
        let max_chunks = total_size_bytes
            .checked_div(buffer_size_bytes)
            .ok_or_else(|| {
                PlatformError::FileIo("invalid file copy buffer configuration".to_string())
            })?
            .saturating_add(EXTRA_COPY_CHUNKS);
        if max_chunks == 0 {
            return Err(PlatformError::FileIo(
                "invalid file copy iteration budget".to_string(),
            ));
        }

        for _ in 0..max_chunks {
            let bytes_read = source.read(&mut buffer)?;
            if bytes_read == 0 {
                break;
            }

            dest.write_all(&buffer[..bytes_read])?;
            copied_bytes = copied_bytes.saturating_add(bytes_read as u64);
            progress_callback(copied_bytes, total_size_bytes);
        }

        Ok(())
    }
}

/// Query available disk space via `statvfs` (Unix) or fallback.
///
/// Returns available bytes for unprivileged users. Walks up the path to find
/// an existing ancestor if the target doesn't exist yet.
#[cfg(unix)]
fn existing_disk_probe_path(path: &Path) -> Result<std::path::PathBuf, PlatformError> {
    // Walk up to find an existing ancestor directory.
    let check_path = if path.exists() {
        path.to_path_buf()
    } else {
        path.ancestors()
            .find(|candidate| candidate.exists())
            .unwrap_or_else(|| Path::new("/"))
            .to_path_buf()
    };

    if check_path.exists() {
        Ok(check_path)
    } else {
        Err(PlatformError::FileIo(format!(
            "disk-space probe path disappeared: {}",
            check_path.display()
        )))
    }
}

#[cfg(unix)]
fn widening_u64<T: Into<u64>>(value: T) -> u64 {
    value.into()
}

#[cfg(unix)]
fn disk_available_bytes(path: &Path) -> Result<u64, PlatformError> {
    use std::ffi::CString;
    use std::mem::MaybeUninit;

    let check_path = existing_disk_probe_path(path)?;

    let c_path =
        CString::new(check_path.to_str().ok_or_else(|| {
            PlatformError::FileIo("path contains non-UTF8 characters".to_string())
        })?)
        .map_err(|e| PlatformError::FileIo(format!("path contains null byte: {e}")))?;

    let mut stat = MaybeUninit::<libc::statvfs>::uninit();

    // SAFETY: c_path is a valid null-terminated string, stat is properly aligned
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), stat.as_mut_ptr()) };

    if rc != 0 {
        return Err(std::io::Error::last_os_error().into());
    }

    // SAFETY: statvfs succeeded, stat is initialized
    let stat = unsafe { stat.assume_init() };
    let available_bytes = widening_u64(stat.f_bavail).saturating_mul(widening_u64(stat.f_frsize));
    Ok(available_bytes)
}

#[cfg(not(unix))]
fn disk_available_bytes(_path: &Path) -> Result<u64, PlatformError> {
    const FALLBACK_AVAILABLE_SPACE_BYTES: u64 = 1_073_741_824;

    // Conservative fallback for non-Unix platforms.
    Ok(FALLBACK_AVAILABLE_SPACE_BYTES)
}

#[cfg(test)]
mod tests {
    use super::fs_utils;
    use std::fs;

    #[cfg(unix)]
    #[test]
    fn disk_probe_uses_existing_ancestor_for_missing_target() {
        let temp_dir = tempfile::tempdir().expect("tempdir");
        let missing_child = temp_dir.path().join("missing").join("file.bin");

        let probe_path = super::existing_disk_probe_path(&missing_child).expect("probe path");

        assert_eq!(probe_path, temp_dir.path());
    }

    #[cfg(unix)]
    #[test]
    fn disk_available_accepts_missing_descendant_without_panicking() {
        let temp_dir = tempfile::tempdir().expect("tempdir");
        let missing_child = temp_dir.path().join("missing").join("file.bin");

        let available = fs_utils::get_available_space(&missing_child).expect("available space");

        assert!(available > 0);
    }

    #[test]
    fn copy_file_with_progress_handles_empty_files() {
        let temp_dir = tempfile::tempdir().expect("tempdir");
        let source = temp_dir.path().join("source.bin");
        let destination = temp_dir.path().join("destination.bin");
        fs::write(&source, b"").expect("write source");

        fs_utils::copy_file_with_progress(&source, &destination, |_copied, _total| {})
            .expect("copy empty file");

        assert_eq!(fs::read(&destination).expect("read destination"), b"");
    }
}
