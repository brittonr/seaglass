//! Utilities for optimized lazy DataFrame operations
//!
//! This module provides utilities to minimize DataFrame cloning
//! when working with lazy evaluation in Polars.

use polars::prelude::*;
use seaglass_dataframe_model::shared_df::SharedDataFrame;

/// Convert SharedDataFrame to LazyFrame without unnecessary cloning
///
/// This function checks if we can avoid cloning by using Arc::try_unwrap
/// or Rc::try_unwrap when we have sole ownership of the DataFrame.
pub fn shared_to_lazy_optimized(shared_df: SharedDataFrame) -> LazyFrame {
    #[cfg(target_arch = "wasm32")]
    {
        // Try to get ownership without cloning if we're the only reference
        match std::rc::Rc::try_unwrap(shared_df) {
            Ok(df) => df.lazy(),
            Err(rc) => {
                // Multiple references exist, we must clone
                (*rc).clone().lazy()
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        // Try to get ownership without cloning if we're the only reference
        match std::sync::Arc::try_unwrap(shared_df) {
            Ok(df) => df.lazy(),
            Err(arc) => {
                // Multiple references exist, we must clone
                (*arc).clone().lazy()
            }
        }
    }
}

/// Convert SharedDataFrame reference to LazyFrame
///
/// This always requires a clone since we only have a reference.
pub fn shared_ref_to_lazy(shared_df: &SharedDataFrame) -> LazyFrame {
    (*shared_df.as_ref()).clone().lazy()
}

/// Batch multiple transformations to reduce intermediate DataFrames
///
/// Instead of collecting after each transformation, this function
/// applies multiple transformations in a single lazy operation.
pub fn batch_transform_lazy<F>(
    input: LazyFrame,
    transformations: Vec<F>,
) -> Result<LazyFrame, PolarsError>
where
    F: Fn(LazyFrame) -> LazyFrame,
{
    let mut result = input;
    for transform in transformations {
        result = transform(result);
    }
    Ok(result)
}
