//! Functional core: pure regex transformation logic

use crate::registry::*;
use polars::prelude::*;
type SchemaError = seaglass_types::errors::SchemaError;
type HashMap<K, V> = std::collections::HashMap<K, V>;

// RegexExtract transformation - extract text matching a pattern
include!("patterns/extract.rs");
include!("patterns/validate.rs");
include!("patterns/replace.rs");

pub fn regex_transformations() -> Vec<(&'static str, crate::registry::BoxedTransformation)> {
    vec![
        ("RegexExtract", Box::new(RegexExtractTransformation)),
        ("RegexValidate", Box::new(RegexValidateTransformation)),
        ("RegexReplace", Box::new(RegexReplaceTransformation)),
    ]
}
