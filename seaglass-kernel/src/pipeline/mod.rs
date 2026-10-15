mod parts {
    include!("input.rs");
    include!("config.rs");
    include!("spec.rs");
    include!("tests.rs");
}

/// Input-source owner module for durable pipeline input references.
pub mod input {
    pub use super::parts::InputSource;
}

/// Configuration owner module for durable pipeline execution and validation settings.
pub mod config {
    pub use super::parts::{
        ExecutionConfig, IoConfig, Metadata, OutputMode, TransformationSpec,
        TransformationValidation, ValidationConfig, ValidationMode, ValidationSpec,
    };
}

/// Specification owner module for durable pipeline and node contracts.
pub mod spec {
    pub use super::parts::{NodeSpec, PipelineSpec};
}

pub use parts::*;

#[cfg(test)]
mod owner_module_tests {
    use super::{input, InputSource};

    #[test]
    fn input_owner_module_preserves_compatibility_export() {
        let owner_source = input::InputSource::Node(alloc::string::String::from("node_valid"));
        let compatibility_source = InputSource::Node(alloc::string::String::from("node_valid"));

        assert_eq!(owner_source, compatibility_source);
        assert!(owner_source.is_valid_node_ref());
    }

    #[test]
    fn input_owner_module_flags_invalid_node_refs() {
        let owner_source = input::InputSource::Node(alloc::string::String::from("legacy"));

        assert!(!owner_source.is_valid_node_ref());
    }
}
