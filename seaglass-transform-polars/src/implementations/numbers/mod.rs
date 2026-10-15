//! Functional core: numeric transformation implementations
//!
//! This module provides all numeric transformations organized into focused sub-modules.
//! The transformations are grouped by functionality:
//! - Basic operations: Round, Abs, Floor, Ceil
//! - Arithmetic operations: Add, Subtract, Multiply, Divide
//! - Advanced operations: Power, Sqrt, Log, Mod

pub mod advanced;
pub mod arithmetic;
pub mod basic;
pub mod common;

// Re-export all transformations for convenience
pub use basic::{AbsTransformation, CeilTransformation, FloorTransformation, RoundTransformation};

pub use arithmetic::{
    AddTransformation, DivideTransformation, MultiplyTransformation, SubtractTransformation,
};

pub use advanced::{LogTransformation, ModTransformation, PowerTransformation, SqrtTransformation};

/// Build all Polars-backed numeric transformations in deterministic registration order.
pub fn numeric_transformations() -> Vec<(&'static str, crate::registry::BoxedTransformation)> {
    vec![
        ("Round", Box::new(RoundTransformation)),
        ("Abs", Box::new(AbsTransformation)),
        ("Floor", Box::new(FloorTransformation)),
        ("Ceil", Box::new(CeilTransformation)),
        ("Add", Box::new(AddTransformation)),
        ("Subtract", Box::new(SubtractTransformation)),
        ("Multiply", Box::new(MultiplyTransformation)),
        ("Divide", Box::new(DivideTransformation)),
        ("Power", Box::new(PowerTransformation)),
        ("Sqrt", Box::new(SqrtTransformation)),
        ("Log", Box::new(LogTransformation)),
        ("Mod", Box::new(ModTransformation)),
    ]
}

// ============================================================================
// TESTS
// ============================================================================
