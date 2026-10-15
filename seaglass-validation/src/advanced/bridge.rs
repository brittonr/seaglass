//! Functional core: converts sqlparser AST (`sqlparser::sqlparser::ast::Expr`) into
//! `super::validation_types::ValidationExpression` AST used by the advanced validation system.
//!
//! This bridge allows the SQL expression parser to feed into the
//! validation engine without coupling the expression crate to validation types.

include!("bridge/public.rs");
include!("bridge/reject.rs");
include!("bridge/simple.rs");
include!("bridge/complex.rs");
include!("bridge/ops.rs");
include!("bridge/tests.rs");
