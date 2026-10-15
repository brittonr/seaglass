//! Expression type checker — validates AST expressions against a column schema.
//!
//! # FCIS: Functional Core
//!
//! Pure function: walks `sqlparser::ast::Expr` and infers the result type
//! given a column schema. No I/O, no side effects.
//!
//! Mirrors the structure of `polars_translator` — same AST nodes, same match
//! arms, but returns `ExprType` instead of `polars::Expr`.

include!("infer/model.rs");
include!("infer/core.rs");
include!("infer/ops.rs");
include!("infer/calls.rs");
include!("infer/types.rs");

#[cfg(test)]
mod tests {
    include!("infer/tests/a.rs");
    include!("infer/tests/b.rs");
}
