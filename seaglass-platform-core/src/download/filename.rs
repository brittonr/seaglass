//! Pure download filename validation and sanitization.

const PATH_SEPARATOR_REPLACEMENT: char = '_';
const RESERVED_WINDOWS_NAMES: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Sanitize a caller-provided download filename before a platform shell writes it.
pub fn sanitize(filename: &str) -> Result<String, crate::PlatformError> {
    let sanitized = replace_unsafe_chars(filename);
    validate_sanitized(&sanitized)?;
    Ok(sanitized)
}

fn replace_unsafe_chars(filename: &str) -> String {
    filename
        .chars()
        .map(|character| match character {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => PATH_SEPARATOR_REPLACEMENT,
            character if character.is_control() => PATH_SEPARATOR_REPLACEMENT,
            character => character,
        })
        .collect()
}

fn validate_sanitized(sanitized: &str) -> Result<(), crate::PlatformError> {
    if sanitized.trim().is_empty() {
        return Err(crate::PlatformError::FileIo(
            "Filename cannot be empty".to_string(),
        ));
    }

    if is_reserved_windows_name(sanitized) {
        return Err(crate::PlatformError::FileIo(
            "Filename is a reserved system name".to_string(),
        ));
    }

    debug_assert!(!sanitized.contains('/'));
    debug_assert!(!sanitized.contains('\\'));
    Ok(())
}

fn is_reserved_windows_name(filename: &str) -> bool {
    let lower = filename.to_lowercase();
    RESERVED_WINDOWS_NAMES.contains(&lower.as_str())
}

#[cfg(test)]
mod tests {
    use super::sanitize;

    const SAFE_FILE_NAME: &str = "export.csv";
    const PATH_SHAPED_FILE_NAME: &str = "nested/export.csv";
    const SANITIZED_PATH_SHAPED_FILE_NAME: &str = "nested_export.csv";
    const RESERVED_FILE_NAME: &str = "CON";

    #[test]
    fn sanitize_keeps_safe_name() {
        let sanitized = sanitize(SAFE_FILE_NAME).expect("safe filename passes");

        assert_eq!(sanitized, SAFE_FILE_NAME);
    }

    #[test]
    fn sanitize_rewrites_path_separators() {
        let sanitized = sanitize(PATH_SHAPED_FILE_NAME).expect("path-shaped filename sanitizes");

        assert_eq!(sanitized, SANITIZED_PATH_SHAPED_FILE_NAME);
    }

    #[test]
    fn sanitize_rejects_empty_name() {
        let error = sanitize(" ").expect_err("empty filename should fail");

        assert_file_error_contains(error, "empty");
    }

    #[test]
    fn sanitize_rejects_reserved_name() {
        let error = sanitize(RESERVED_FILE_NAME).expect_err("reserved filename should fail");

        assert_file_error_contains(error, "reserved");
    }

    fn assert_file_error_contains(error: crate::PlatformError, needle: &str) {
        let crate::PlatformError::FileIo(message) = error else {
            panic!("expected file error");
        };
        assert!(message.contains(needle), "message was {message:?}");
    }
}
