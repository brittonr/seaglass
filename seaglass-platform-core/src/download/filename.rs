//! Pure download filename validation and sanitization.

const PATH_SEPARATOR_REPLACEMENT: char = '_';
const RESERVED_WINDOWS_NAMES: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "com¹", "com²", "com³", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8",
    "lpt9", "lpt¹", "lpt²", "lpt³",
];

/// Sanitize a caller-provided download filename before a platform shell writes it.
/// Device names remain reserved when followed by one or more extensions.
/// Trailing spaces and periods are rejected rather than silently changing the name.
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

    if sanitized.ends_with([' ', '.']) {
        return Err(crate::PlatformError::FileIo(
            "Filename cannot end with a space or period".to_string(),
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
    let base_name = filename.split_once('.').map_or(filename, |(base, _)| base);
    RESERVED_WINDOWS_NAMES
        .iter()
        .any(|reserved| base_name.eq_ignore_ascii_case(reserved))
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
        assert!(matches!(
            sanitize(" "),
            Err(crate::PlatformError::FileIo(_))
        ));
    }

    #[test]
    fn sanitize_rejects_reserved_name() {
        assert!(matches!(
            sanitize(RESERVED_FILE_NAME),
            Err(crate::PlatformError::FileIo(_))
        ));
    }

    #[test]
    fn sanitize_rejects_device_names_with_extensions() {
        for filename in [
            "CON.csv",
            "prn.json",
            "AuX.txt",
            "NuL.tar.gz",
            "COM1.csv",
            "com9.txt",
            "lpt1.csv",
            "LPT9.tar.gz",
        ] {
            assert!(
                matches!(sanitize(filename), Err(crate::PlatformError::FileIo(_))),
                "accepted reserved filename {filename:?}"
            );
        }
    }

    #[test]
    fn sanitize_rejects_superscript_device_names() {
        for filename in [
            "COM¹",
            "COM²",
            "COM³",
            "LPT¹",
            "LPT²",
            "LPT³",
            "com¹.csv",
            "COM².txt",
            "COM³.tar.gz",
            "LPT¹.csv",
            "lpt².txt",
            "LPT³.json",
        ] {
            assert!(
                matches!(sanitize(filename), Err(crate::PlatformError::FileIo(_))),
                "accepted reserved filename {filename:?}"
            );
        }
    }

    #[test]
    fn sanitize_preserves_nonreserved_device_lookalikes() {
        for filename in [
            "COM0.csv",
            "COM10.csv",
            "LPT0.txt",
            "LPT10.txt",
            "console.csv",
            "auxiliary.json",
            "nul_report.csv",
            ".con",
            "résumé.csv",
        ] {
            assert_eq!(
                sanitize(filename).expect("ordinary filename passes"),
                filename
            );
        }
    }

    #[test]
    fn sanitize_rejects_directory_aliases() {
        for filename in [".", ".."] {
            assert!(
                matches!(sanitize(filename), Err(crate::PlatformError::FileIo(_))),
                "accepted directory alias {filename:?}"
            );
        }
    }

    #[test]
    fn sanitize_rejects_trailing_spaces_and_periods() {
        for filename in ["...", "report.csv.", "report.csv ", "report.csv. ", ".. "] {
            assert!(
                matches!(sanitize(filename), Err(crate::PlatformError::FileIo(_))),
                "accepted ambiguous filename {filename:?}"
            );
        }
    }

    #[test]
    fn sanitize_preserves_internal_spaces_and_periods() {
        for filename in [".profile", "customer report.v2.csv", "a..b.csv"] {
            assert_eq!(
                sanitize(filename).expect("ordinary filename passes"),
                filename
            );
        }
    }
}
