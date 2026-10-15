//! Polars translator — converts sqlparser AST to Polars lazy expressions.
//!
//! # FCIS: Functional Core
//!
//! Pure translation from `sqlparser::ast::Expr` to `polars::prelude::Expr`.
//! No I/O, no side effects. Each sqlparser node type maps to a Polars
//! expression builder call.

include!("xlate/budget.rs");
include!("xlate/core.rs");
include!("xlate/ops.rs");
include!("xlate/call.rs");
include!("xlate/ast_literal.rs");
include!("xlate/tail.rs");
include!("xlate/tests.rs");
