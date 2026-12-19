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
include!("xlate/call/winutil.rs");
include!("xlate/call/jsonops.rs");
include!("xlate/call/jsonpatch.rs");
include!("xlate/call/jsonpath.rs");
include!("xlate/call/printfparse.rs");
include!("xlate/call/printfval.rs");
include!("xlate/call/printfrow.rs");
include!("xlate/call/fmtparse.rs");
include!("xlate/call/fmtrender.rs");
include!("xlate/call/numfmt.rs");
include!("xlate/call/rangetype.rs");
include!("xlate/call/stats.rs");
include!("xlate/call/colconcat.rs");
include!("xlate/call/listmetric.rs");
include!("xlate/call/listbit.rs");
include!("xlate/call/listbin.rs");
include!("xlate/call/listprod.rs");
include!("xlate/call/listlambda.rs");
include!("xlate/ast_literal.rs");
include!("xlate/tail.rs");
include!("xlate/tests.rs");
