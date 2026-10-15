#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Bounded Steel Lisp evaluator boundary types for Seaglass.
//!
//! This crate intentionally exposes only Seaglass-owned request, result, and
//! diagnostic types. Product runtime entrypoints must opt in separately before
//! any Steel-backed script is executable.

mod parts {
    include!("parts/constants.rs");
    include!("parts/request.rs");
    include!("parts/value.rs");
    include!("parts/engine.rs");
    include!("parts/checks.rs");
}

pub use parts::*;

pub mod request_owner {
    pub use crate::{
        evaluate_request, SteelEvalOptions, SteelEvalRequest, SteelTransformationSpec,
        DEFAULT_MAX_INPUT_ROWS, DEFAULT_MAX_OUTPUT_ROWS, DEFAULT_MAX_SCRIPT_BYTES,
        DEFAULT_MAX_VALUE_DEPTH, DEFAULT_PRELUDE_VERSION, STEEL_SCRIPT_FINGERPRINT_VERSION,
    };
}

pub mod value_owner {
    pub use crate::{
        SteelBoundaryError, SteelDiagnostic, SteelDiagnosticKind, SteelEvalMetadata,
        SteelEvalResult, SteelOutputContract, SteelOutputShape, SteelScalarType, SteelValue,
        STEEL_EVALUATOR_VERSION,
    };
}

pub mod literal_owner {
    pub use crate::{render_program, steel_literal};
}

#[cfg(test)]
mod tests {
    use super::*;

    include!("parts/tests/core.rs");
    include!("parts/tests/engine.rs");
}
