//! Functional core: modular string transformation implementations
//!
//! This module organizes string transformations into focused sub-modules:
//!
//! - `basic`: Simple case changes and trimming operations
//! - `manipulation`: Text manipulation (replace, substring, split, concatenate)
//! - `analysis`: String analysis functions (length, contains, starts_with, ends_with)
//! - `advanced`: Complex operations (regex-based transformations)
//! - `common`: Shared utilities and constants

pub mod advanced;
pub mod analysis;
pub mod basic;
pub mod common;
pub mod manipulation;

// Re-export all transformations for easy access
pub use basic::{
    CapitalizeTransformation, LowerCaseTransformation, TrimTransformation, UpperCaseTransformation,
};

pub use manipulation::{
    ConcatenateTransformation, PadLeftTransformation, PadRightTransformation,
    ReplaceTransformation, SplitTransformation, SubstringTransformation,
};

pub use analysis::{
    ContainsTransformation, EndsWithTransformation, LengthTransformation, StartsWithTransformation,
};

pub use advanced::{NormalizeWhitespaceTransformation, RemoveNonAlphanumericTransformation};

/// Build all Polars-backed string transformations in deterministic registration order.
pub fn string_transformations() -> Vec<(&'static str, crate::registry::BoxedTransformation)> {
    vec![
        ("Replace", Box::new(ReplaceTransformation)),
        ("Capitalize", Box::new(CapitalizeTransformation)),
        ("Trim", Box::new(TrimTransformation)),
        ("UpperCase", Box::new(UpperCaseTransformation)),
        ("LowerCase", Box::new(LowerCaseTransformation)),
        ("Substring", Box::new(SubstringTransformation)),
        ("PadLeft", Box::new(PadLeftTransformation)),
        ("PadRight", Box::new(PadRightTransformation)),
        ("Concatenate", Box::new(ConcatenateTransformation)),
        ("Split", Box::new(SplitTransformation)),
        ("Length", Box::new(LengthTransformation)),
        ("Contains", Box::new(ContainsTransformation)),
        ("StartsWith", Box::new(StartsWithTransformation)),
        ("EndsWith", Box::new(EndsWithTransformation)),
        (
            "RemoveNonAlphanumeric",
            Box::new(RemoveNonAlphanumericTransformation),
        ),
        (
            "NormalizeWhitespace",
            Box::new(NormalizeWhitespaceTransformation),
        ),
    ]
}
