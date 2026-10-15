//! Compatibility facade for mapping collection export/import helpers.
//!
//! The canonical owner for this bridge slice is
//! `seaglass_transform_polars::implementations::data_ops::mapping_io`, because
//! that crate owns `MappingCollection`, `MappingRule`, and the mapping I/O
//! adapter effects. This module preserves historical `seaglass-mapping` imports.

pub use seaglass_transform_polars::implementations::data_ops::mapping_io::{
    build_transformations_from_mappings, format_import_result, generate_mapping_collection_nickel,
    generate_mapping_collection_nickel_at, transformation_to_mapping_rule,
};
