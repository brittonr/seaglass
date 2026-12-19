#![allow(clippy::module_name_repetitions)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::path_segment_repetition,
        tigerstyle::numeric_units,
        tigerstyle::assertion_density,
        reason = "kernel facade modules and tests preserve domain names across editor, pipeline, and validation surfaces"
    )
)]
#![no_std]

extern crate alloc;

pub mod chart;
pub mod redaction;
pub mod suggest;

#[path = "pipeline/mod.rs"]
mod durable;
#[path = "editor/mod.rs"]
mod edit;
pub mod editor {
    pub use crate::edit::*;
}
pub mod pipeline {
    pub use crate::durable::*;
}
pub mod validation;
