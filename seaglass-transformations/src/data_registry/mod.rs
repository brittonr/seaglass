//! Compatibility facade for specialized Polars data transformations.

pub mod conditional_split;

pub use seaglass_transform_polars::data_registry::conditional_split::ConditionalSplitTransformation;
pub use seaglass_transform_polars::data_registry::{
    AggregateTransformation, SqlQueryTransformation,
};
