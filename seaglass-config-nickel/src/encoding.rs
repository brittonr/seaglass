//! Serialize Pipeline structs to idiomatic Nickel using stdlib helpers.
//!
//! Functional core: converts Pipeline JSON to human-friendly Nickel using
//! stdlib functions from transforms.ncl and patterns.ncl.
//!
//! The central data structure is `TRANSFORM_TABLE` — a declarative mapping
//! from transformation type names to stdlib function names and parameter specs.
//! Adding a new transformation type requires one table entry instead of
//! changes in three separate match arms.

include!("encoding/first.rs");
include!("encoding/second.rs");
include!("encoding/sixth.rs");
include!("encoding/third.rs");
include!("encoding/fourth.rs");
include!("encoding/seventh.rs");
include!("encoding/fifth.rs");
