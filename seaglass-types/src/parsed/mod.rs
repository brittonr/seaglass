//! Parsed types that encode validity at the type level.
//!
//! Each type can only be constructed through a parsing constructor that
//! validates the input. Once constructed, the value is guaranteed valid.
//! This follows the "parse, don't validate" principle: push validation
//! to system boundaries and use the type system to carry proof of validity.

#[path = "parse/error.rs"]
mod input_failure;
#[path = "file/format.rs"]
mod input_kind;
#[path = "param/parser.rs"]
mod input_reader;
#[path = "transform/type.rs"]
mod operation_kind;
#[path = "typed/params.rs"]
mod parameter_values;
#[path = "column/ref.rs"]
mod reference_value;
mod semver;

pub use input_failure::ParseError;
pub use input_kind::ParsedFileFormat;
pub use input_reader::parse_params_from_metadata;
pub use operation_kind::TransformationType;
pub use parameter_values::{ParsedParams, TypedParam, TypedParamAccessError};
pub use reference_value::ColumnRef;
pub use semver::SemVer;
