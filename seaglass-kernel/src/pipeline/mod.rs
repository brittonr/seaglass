mod parts {
    include!("node/id.rs");
    include!("input.rs");
    include!("params.rs");
    include!("config.rs");
    include!("config/format.rs");
    include!("config/credential.rs");
    include!("config/credential/prose.rs");
    include!("config/provider.rs");
    include!("config/provider/transform.rs");
    include!("config/io.rs");
    include!("config/execution.rs");
    include!("spec.rs");
    include!("tests.rs");
    include!("tests/wave8.rs");
}

/// Input-source owner module for durable pipeline input references.
pub mod input {
    pub use super::parts::{InputSource, NodeId, NodeIdError};
}

/// Configuration owner module for durable pipeline execution and validation settings.
pub mod config {
    pub use super::parts::{
        ExecutionConfig, InputEndpoint, IoConfig, Metadata, OutputEndpoint, OutputMode,
        ParquetCompression, ParquetOptions, ParsedFileFormat, ProviderEndpointRequest,
        ProviderEndpointSpec, ProviderParameter, ProviderParameterRef, ProviderTransformSpec,
        TransformationSpec, TransformationValidation, ValidationConfig, ValidationMode,
        ValidationSpec, PROVIDER_TRANSFORM_TYPE_NAME,
    };
}

/// Specification owner module for durable pipeline and node contracts.
pub mod spec {
    pub use super::parts::{NodeId, NodeIdError, NodeRoleKind, NodeSpec, PipelineSpec};
}

pub use parts::*;
