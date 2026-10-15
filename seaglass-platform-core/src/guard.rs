//! Pure storage-key validation helpers shared by storage adapters.

const NUL_CHARACTER: char = '\0';
const POSIX_PATH_SEPARATOR: char = '/';
const WINDOWS_PATH_SEPARATOR: char = '\\';
const CURRENT_DIRECTORY_ALIAS: &str = ".";
const PARENT_DIRECTORY_ALIAS: &str = "..";
const WINDOWS_RESERVED_FILE_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Validate a storage key before an adapter maps it to browser or filesystem storage.
///
/// Keys are allowed to contain ordinary Unicode text, but must not be empty or
/// path-shaped. Native adapters commonly map keys to filenames, so separators
/// and NUL bytes are rejected in the pure core before shell code performs I/O.
pub fn validate_storage_key(key: &str) -> Result<(), crate::PlatformError> {
    match invalid_storage_key_reason(key) {
        Some(reason) => Err(crate::PlatformError::Storage(reason.to_string())),
        None => Ok(()),
    }
}

fn invalid_storage_key_reason(key: &str) -> Option<&'static str> {
    if key.trim().is_empty() {
        return Some("storage key must not be empty");
    }
    if key.contains(NUL_CHARACTER) {
        return Some("storage key must not contain NUL bytes");
    }
    if key.contains(POSIX_PATH_SEPARATOR) || key.contains(WINDOWS_PATH_SEPARATOR) {
        return Some("storage key must not contain path separators");
    }
    if is_reserved_storage_key(key) {
        return Some("storage key must not use a reserved filename");
    }
    None
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "case-insensitive reserved-name iteration is not available through stable const APIs"
    )
)]
fn is_reserved_storage_key(key: &str) -> bool {
    let trimmed_key = key.trim();
    trimmed_key == CURRENT_DIRECTORY_ALIAS
        || trimmed_key == PARENT_DIRECTORY_ALIAS
        || WINDOWS_RESERVED_FILE_NAMES
            .iter()
            .any(|reserved_name| trimmed_key.eq_ignore_ascii_case(reserved_name))
}

#[cfg(test)]
mod tests {
    #[test]
    fn simple_storage_key_is_valid() {
        assert!(super::validate_storage_key("preset_1").is_ok());
    }

    #[test]
    fn unicode_storage_key_is_valid() {
        assert!(super::validate_storage_key("analysis_Δ").is_ok());
    }

    #[test]
    fn empty_storage_key_is_rejected() {
        let error = super::validate_storage_key("").expect_err("empty key must fail");

        assert_storage_error_contains(error, "empty");
    }

    #[test]
    fn whitespace_storage_key_is_rejected() {
        let error = super::validate_storage_key("   ").expect_err("whitespace key must fail");

        assert_storage_error_contains(error, "empty");
    }

    #[test]
    fn storage_key_with_posix_separator_is_rejected() {
        let error = super::validate_storage_key("dir/key").expect_err("path key must fail");

        assert_storage_error_contains(error, "path separators");
    }

    #[test]
    fn storage_key_with_windows_separator_is_rejected() {
        let error = super::validate_storage_key("dir\\key").expect_err("path key must fail");

        assert_storage_error_contains(error, "path separators");
    }

    #[test]
    fn storage_key_with_nul_is_rejected() {
        let error = super::validate_storage_key("key\0tail").expect_err("NUL key must fail");

        assert_storage_error_contains(error, "NUL");
    }

    #[test]
    fn current_directory_storage_key_is_rejected() {
        let error = super::validate_storage_key(".").expect_err("reserved key must fail");

        assert_storage_error_contains(error, "reserved");
    }

    #[test]
    fn parent_directory_storage_key_is_rejected() {
        let error = super::validate_storage_key("..").expect_err("reserved key must fail");

        assert_storage_error_contains(error, "reserved");
    }

    #[test]
    fn windows_reserved_storage_key_is_rejected() {
        let error = super::validate_storage_key("con").expect_err("reserved key must fail");

        assert_storage_error_contains(error, "reserved");
    }

    fn assert_storage_error_contains(error: crate::PlatformError, needle: &str) {
        let crate::PlatformError::Storage(message) = error else {
            panic!("expected storage error");
        };
        assert!(message.contains(needle), "message was {message:?}");
    }
}
