//! Functional core: modular transformation implementations

pub mod cast_types;
pub mod conditional_ops;
pub mod data_ops;
pub mod datetime_ops;
pub mod numeric_ops;
pub mod regex_ops;
pub mod string_ops;
pub mod type_ops;

// Re-export registration functions for convenience
pub use conditional_ops::register_conditional_transformations;
pub use data_ops::register_data_transformations;
pub use datetime_ops::register_datetime_transformations;
pub use numeric_ops::register_numeric_transformations;
pub use regex_ops::register_regex_transformations;
pub use string_ops::register_string_transformations;
pub use type_ops::register_type_transformations;

// Re-export type-safe enums
pub use cast_types::CastDataType;
