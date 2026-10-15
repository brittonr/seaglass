//! Migration adapters for integrating seaglass-sql with existing Seaglass code
//!
//! # FCIS: Functional Core
//!
//! All adapters are pure transformations — converting between expression types
//! and Polars expressions with no I/O or side effects.
//!
//! This module provides adapters to bridge the new expression system with the existing
//! transformation and validation infrastructure, allowing gradual migration while
//! maintaining backward compatibility.

mod expr;
mod filter;
mod ops;
mod rules;

pub mod expression_adapter {
    pub use super::expr::*;
}

pub mod transformation_adapter {
    pub use super::ops::*;
}

pub mod validation_adapter {
    pub use super::rules::*;
}

pub mod where_clause_adapter {
    pub use super::filter::*;
}

pub use expr::ExpressionAdapter;
pub use filter::WhereClauseAdapter;
pub use ops::{ExpressionTransformation, TransformationAdapter};
pub use rules::{ValidationAdapter, ValidationContext};

/// Common value type for adapters
#[derive(Debug, Clone, PartialEq)]
pub enum AdapterValue {
    Null,
    Boolean(bool),
    Integer(i64),
    Float(f64),
    String(String),
    Date(String),
    DateTime(String),
    List(Vec<AdapterValue>),
}

/// Convert a sqlparser value to AdapterValue
pub fn sqlparser_value_to_adapter(
    val: &sqlparser::ast::Value,
) -> crate::error::Result<AdapterValue> {
    match val {
        sqlparser::ast::Value::Null => Ok(AdapterValue::Null),
        sqlparser::ast::Value::Boolean(b) => Ok(AdapterValue::Boolean(*b)),
        sqlparser::ast::Value::Number(n, _) => {
            // Try to parse as integer first, fall back to float
            if let Ok(i) = n.parse::<i64>() {
                Ok(AdapterValue::Integer(i))
            } else if let Ok(f) = n.parse::<f64>() {
                Ok(AdapterValue::Float(f))
            } else {
                Err(crate::error::ExpressionError::SyntaxError(format!(
                    "Invalid number format: {n}"
                )))
            }
        }
        sqlparser::ast::Value::SingleQuotedString(s) => Ok(AdapterValue::String(s.clone())),
        sqlparser::ast::Value::DoubleQuotedString(s) => Ok(AdapterValue::String(s.clone())),
        _ => Err(crate::error::ExpressionError::UnsupportedType(format!(
            "Value type not supported: {val:?}"
        ))),
    }
}
