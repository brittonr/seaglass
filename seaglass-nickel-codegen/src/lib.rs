#![allow(clippy::module_name_repetitions)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

//! Shared Nickel constants code generation implementation.

pub mod codegen {
    pub mod engine;
}

pub mod codegen_engine {
    pub use crate::codegen::engine::*;
}

mod driver;

pub use driver::run_from_env;
