//! Platform error types
//!
//! Unified error handling for platform-specific operations

/// Platform-specific operation errors
#[derive(thiserror::Error, Debug)]
pub enum PlatformError {
    #[error("Storage operation failed: {0}")]
    Storage(String),

    #[error("File I/O operation failed: {0}")]
    FileIo(String),

    #[error("Serialization failed: {0}")]
    Serialization(String),

    #[error("Deserialization failed: {0}")]
    Deserialization(String),

    #[error("Memory operation failed: {0}")]
    Memory(String),

    #[error("Platform not supported: {0}")]
    UnsupportedPlatform(String),

    #[error("Web API error: {0}")]
    WebApi(String),

    #[error("Permission denied: {0}")]
    PermissionDenied(String),

    #[error("Resource not found: {0}")]
    NotFound(String),
}

impl From<std::io::Error> for PlatformError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            tigerstyle::foreign_enum_catch_all,
            reason = "the non-exhaustive standard ErrorKind requires a fallback and the From trait is non-const"
        )
    )]
    fn from(err: std::io::Error) -> Self {
        match err.kind() {
            std::io::ErrorKind::NotFound => PlatformError::NotFound(err.to_string()),
            std::io::ErrorKind::PermissionDenied => {
                PlatformError::PermissionDenied(err.to_string())
            }
            _ => PlatformError::FileIo(err.to_string()),
        }
    }
}

impl From<serde_json::Error> for PlatformError {
    fn from(err: serde_json::Error) -> Self {
        if err.is_data() {
            PlatformError::Deserialization(err.to_string())
        } else {
            PlatformError::Serialization(err.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    #[test]
    fn io_not_found_maps_to_not_found() {
        let error = super::PlatformError::from(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "missing file",
        ));

        assert!(
            matches!(error, super::PlatformError::NotFound(message) if message.contains("missing file"))
        );
    }

    #[test]
    fn io_permission_denied_maps_to_permission_denied() {
        let error = super::PlatformError::from(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "blocked",
        ));

        assert!(
            matches!(error, super::PlatformError::PermissionDenied(message) if message.contains("blocked"))
        );
    }

    #[test]
    fn io_other_maps_to_file_io() {
        let error = super::PlatformError::from(std::io::Error::other("other failure"));

        assert!(
            matches!(error, super::PlatformError::FileIo(message) if message.contains("other failure"))
        );
    }

    #[test]
    fn serialization_io_failure_maps_to_serialization() {
        let source = serde_json::to_writer(FailingWriter, &SerializableValue)
            .expect_err("writer must fail during serialization");
        let error = super::PlatformError::from(source);

        assert!(
            matches!(error, super::PlatformError::Serialization(message) if message.contains("write blocked"))
        );
    }

    #[test]
    fn data_parse_failure_maps_to_deserialization() {
        let source =
            serde_json::from_str::<bool>("\"not-a-bool\"").expect_err("string is not a boolean");
        let error = super::PlatformError::from(source);

        assert!(
            matches!(error, super::PlatformError::Deserialization(message) if message.contains("boolean"))
        );
    }

    #[test]
    fn unsupported_target_formats_message() {
        let error = super::PlatformError::UnsupportedPlatform("direct file input".to_string());

        assert_eq!(
            error.to_string(),
            "Platform not supported: direct file input"
        );
    }

    #[derive(serde::Serialize)]
    struct SerializableValue;

    struct FailingWriter;

    impl Write for FailingWriter {
        fn write(&mut self, _buffer: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("write blocked"))
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
}
