#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::explicit_defaults,
        tigerstyle::non_trait_imports,
        tigerstyle::path_segment_repetition,
        reason = "this thin compatibility adapter delegates existing formatter defaults and names to the pure display owner"
    )
)]

//! DataFrame value formatting compatibility wrapper.
//!
//! Imperative shell: convert Polars values into display facts and delegate policy.

use crate::dataframe::polars_format_adapter::{
    display_value_from_any_value, UnsupportedValuePolicy,
};
use polars::prelude::{AnyValue, Series};
use seaglass_display_model::dataframe_format::{
    format_value_lossy, DisplayFormatConfig, ValueFormatStyle,
};

/// Service for formatting DataFrame values for display
pub struct DataFrameFormatter {
    config: DisplayFormatConfig,
}

impl DataFrameFormatter {
    pub fn new() -> Self {
        Self {
            config: DisplayFormatConfig::default(),
        }
    }

    /// Format any DataFrame value as a string
    pub fn format_value(&self, value: &AnyValue) -> String {
        let display_value = display_value_from_any_value(value, UnsupportedValuePolicy::Debug);
        format_value_lossy(&display_value, &self.config, ValueFormatStyle::Formatter)
    }

    /// Format a Series as a string (for debugging/display)
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::usize_in_public_api,
            reason = "series formatting limit feeds directly into Series length comparisons"
        )
    )]
    pub fn format_series(&self, series: &Series, max_items: usize) -> String {
        let mut result = format!("{} [{}]: [", series.name(), series.dtype());

        let n_items = series.len().min(max_items);
        for i in 0..n_items {
            if i > 0 {
                result.push_str(", ");
            }
            if let Ok(value) = series.get(i) {
                result.push_str(&self.format_value(&value));
            }
        }

        if series.len() > max_items {
            result.push_str(", ...");
        }
        result.push(']');

        result
    }
}

impl Default for DataFrameFormatter {
    fn default() -> Self {
        Self::new()
    }
}
