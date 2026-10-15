//! Functional core: advanced numeric transformations (power, sqrt, log, mod)
//!
//! This module provides advanced mathematical operations including power,
//! square root, logarithm, and modulo transformations.

use crate::registry::*;
use polars::prelude::*;
type SchemaError = seaglass_types::errors::SchemaError;
type HashMap<K, V> = std::collections::HashMap<K, V>;

// ============================================================================
// POWER TRANSFORMATION
// ============================================================================

// Power transformation - raises numbers to a power
include!("advanced/power.rs");
include!("advanced/root.rs");
include!("advanced/log.rs");
include!("advanced/modulo.rs");
