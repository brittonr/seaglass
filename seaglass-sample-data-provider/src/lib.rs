#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Bounded deterministic synthetic data generation for production pipelines.
//!
//! Generation is driven by explicit schema or pipeline facts, seed, row count,
//! and mode. Callers own pipeline loading and output file I/O.

pub mod synthetic_data;
