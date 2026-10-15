#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Polars runtime execution for mapping documents.
//!
//! Mapping schema parsing and validation live in `seaglass-mapping-core`.
//! This crate owns DataFrame execution and transformation-registry integration.

pub mod execution_plan;
pub mod executor;
pub mod polars_backend;
pub mod transform_generator;

pub use execution_plan::{MappingExecutionPlan, MappingExecutionPlanner};
pub use executor::{MappingExecutor, MappingExecutorError};
pub use polars_backend::PolarsMappingBackend;
pub use transform_generator::{
    TransformGenerator, TransformGeneratorError, TransformationFactoryFn,
};
