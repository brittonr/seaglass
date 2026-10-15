//! Compatibility facade for Polars-backed data transformations.

pub mod computed_column;
pub mod join;
pub mod mapping_io;
pub mod value_map_expr;

pub use seaglass_transform_polars::implementations::data_ops::{
    AggregateTransformation, AverageTransformation, ComputedColumnTransformation,
    CountTransformation, DeduplicateTransformation, FillNullTransformation, FilterTransformation,
    GroupByTransformation, JoinTransformation, MaxTransformation, MinTransformation,
    SortTransformation, SqlQueryTransformation, SumTransformation, ValueMapExprTransformation,
};

/// Register all data transformations.
pub fn register_data_transformations() -> crate::RegistrationResult {
    use crate::registry::register_transformation;

    let transformations =
        seaglass_transform_polars::implementations::data_ops::data_transformations();
    let transformation_count = transformations.len();
    let mut registered = Vec::with_capacity(transformation_count);
    let mut failed = Vec::with_capacity(transformation_count);

    for (name, transformation) in transformations {
        match register_transformation(name, transformation) {
            Ok(()) => registered.push(name.to_string()),
            Err(error) => failed.push((name.to_string(), error.to_string())),
        }
    }

    crate::RegistrationResult { registered, failed }
}
