//! Re-exports of transformation registry types for component consumption.
//!
//! Components import from here instead of runtime transformation facades when
//! they only need backend-neutral metadata models.

pub use seaglass_registry_model::{
    ParameterDef, ParameterType, TransformationCategory, TransformationMetadata, UiHint,
};

// Re-export mapping types used by components.
pub use seaglass_mapping::bridge as mapping_bridge;
pub use seaglass_transform_polars::implementations::data_ops::mapping_io::{
    detect_format_from_content, MappingCollection,
};
