//! Functional core: text manipulation (replace, substring, split, concat)

use crate::registry::*;
use polars::prelude::*;
type SchemaError = seaglass_types::errors::SchemaError;
type HashMap<K, V> = std::collections::HashMap<K, V>;

// Replace transformation using the new registry system
include!("manipulation/replace.rs");
include!("manipulation/substring.rs");
include!("manipulation/split.rs");
include!("manipulation/concatenate.rs");
include!("manipulation/pad.rs");
