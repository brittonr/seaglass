//! Error types for Nickel evaluation.

use thiserror::Error;

/// Source location from a Nickel evaluation error.
#[derive(Debug, Clone)]
pub struct SourceLocation {
    pub file: Option<String>,
    pub line: u32,
    pub col: u32,
}

/// Errors produced by Nickel evaluation, serialization, and related operations.
#[derive(Debug, Error)]
pub enum NickelError {
    /// Nickel evaluation failed (syntax error, unbound variable, type error, etc.)
    #[error("Nickel evaluation error: {message}")]
    Evaluation {
        message: String,
        /// Source file and span, if available
        location: Option<SourceLocation>,
    },

    /// Contract violation (schema mismatch)
    #[error("Contract violation: {message}")]
    ContractViolation {
        message: String,
        /// Which contract failed
        contract: String,
        /// Where in the config the violation occurred
        location: Option<SourceLocation>,
    },

    /// JSON/serde deserialization into target Rust type failed
    #[error("Deserialization error: {0}")]
    Deserialization(String),

    /// File I/O error
    #[error("File error: {0}")]
    Io(#[from] std::io::Error),

    /// Stdlib import resolution failed (unknown import, preprocessing error)
    #[error("Stdlib resolution error for '{import_name}': {message}")]
    StdlibResolution {
        import_name: String,
        message: String,
    },

    /// Template generation failed (unknown template, malformed content)
    #[error("Template error for '{template_name}': {message}")]
    TemplateGeneration {
        template_name: String,
        message: String,
    },

    /// Rust value → Nickel source serialization failed
    #[error("Serialization error: {message}")]
    Serialization {
        message: String,
        /// Which pipeline/mapping was being serialized, if known
        context: Option<String>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluation_error_display() {
        let err = NickelError::Evaluation {
            message: "unbound variable `x`".into(),
            location: None,
        };
        assert_eq!(
            err.to_string(),
            "Nickel evaluation error: unbound variable `x`"
        );
    }

    #[test]
    fn contract_violation_display() {
        let err = NickelError::ContractViolation {
            message: "expected String, got Number".into(),
            contract: "Pipeline".into(),
            location: None,
        };
        assert_eq!(
            err.to_string(),
            "Contract violation: expected String, got Number"
        );
    }

    #[test]
    fn deserialization_display() {
        let err = NickelError::Deserialization("missing field `type`".into());
        assert_eq!(
            err.to_string(),
            "Deserialization error: missing field `type`"
        );
    }

    #[test]
    fn io_error_display() {
        let err = NickelError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "file not found",
        ));
        assert!(err.to_string().contains("file not found"));
    }

    #[test]
    fn stdlib_resolution_display() {
        let err = NickelError::StdlibResolution {
            import_name: "transforms.ncl".into(),
            message: "file not in embedded stdlib".into(),
        };
        assert_eq!(
            err.to_string(),
            "Stdlib resolution error for 'transforms.ncl': file not in embedded stdlib"
        );
    }

    #[test]
    fn template_generation_display() {
        let err = NickelError::TemplateGeneration {
            template_name: "composed".into(),
            message: "stdlib import failed".into(),
        };
        assert_eq!(
            err.to_string(),
            "Template error for 'composed': stdlib import failed"
        );
    }

    #[test]
    fn serialization_display() {
        let err = NickelError::Serialization {
            message: "recursive structure".into(),
            context: Some("pipeline".into()),
        };
        assert_eq!(err.to_string(), "Serialization error: recursive structure");
    }

    #[test]
    fn serialization_display_no_context() {
        let err = NickelError::Serialization {
            message: "recursive structure".into(),
            context: None,
        };
        assert_eq!(err.to_string(), "Serialization error: recursive structure");
    }
}
