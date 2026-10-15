// ─── Types ───────────────────────────────────────────────────────────────────

/// Column schema: maps column names to their expression types.
pub type Schema = std::collections::HashMap<String, ExprType>;

/// Types that the expression language operates on.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ExprType {
    Boolean,
    Integer,
    Float,
    String,
    Date,
    DateTime,
    Null,
    /// Type could not be determined. Compatible with everything to avoid
    /// false positives — the translator may support expressions we don't
    /// know about yet.
    Unknown,
}

impl ExprType {
    /// True if this type represents a numeric value.
    pub fn is_numeric(&self) -> bool {
        matches!(self, Self::Integer | Self::Float)
    }

    /// True if this type represents a temporal value.
    pub fn is_temporal(&self) -> bool {
        matches!(self, Self::Date | Self::DateTime)
    }

    /// True if this type is compatible with `other` for comparison/unification.
    pub fn is_compatible_with(&self, other: &Self) -> bool {
        if *self == Self::Unknown || *other == Self::Unknown {
            return true;
        }
        if *self == Self::Null || *other == Self::Null {
            return true;
        }
        if self == other {
            return true;
        }
        // Numeric types are compatible with each other
        if self.is_numeric() && other.is_numeric() {
            return true;
        }
        // Temporal types are compatible with each other
        if self.is_temporal() && other.is_temporal() {
            return true;
        }
        false
    }
}

impl std::fmt::Display for ExprType {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "Display trait methods cannot be declared const on the pinned toolchain"
        )
    )]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Boolean => write!(f, "Boolean"),
            Self::Integer => write!(f, "Integer"),
            Self::Float => write!(f, "Float"),
            Self::String => write!(f, "String"),
            Self::Date => write!(f, "Date"),
            Self::DateTime => write!(f, "DateTime"),
            Self::Null => write!(f, "Null"),
            Self::Unknown => write!(f, "Unknown"),
        }
    }
}

/// A type error with context for user-facing messages.
#[derive(Debug, Clone)]
pub struct TypeError {
    pub message: std::string::String,
    pub suggestion: Option<std::string::String>,
}

impl std::fmt::Display for TypeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)?;
        if let Some(ref s) = self.suggestion {
            write!(f, " (hint: {s})")?;
        }
        Ok(())
    }
}

impl std::error::Error for TypeError {}

/// Tiger Style: maximum recursion depth for AST walking.
const MAX_DEPTH: u32 = 64;

// ─── Public API ──────────────────────────────────────────────────────────────

/// Check an expression against a schema and return its result type.
///
/// Returns `Ok(ExprType)` if the expression is type-valid, or `Err(TypeError)`
/// with an actionable message if a type error is detected.
pub fn check(expr: &sqlparser::ast::Expr, schema: &Schema) -> Result<ExprType, TypeError> {
    check_with_depth(expr, schema, 0)
}

/// Check an expression string against a schema. Convenience wrapper that parses then checks.
pub fn check_expression_str(expression: &str, schema: &Schema) -> Result<ExprType, TypeError> {
    let engine = super::create_engine();
    use super::SqlEngine;
    let parsed = engine.parse_expression(expression).map_err(|e| TypeError {
        message: format!("Parse error: {e}"),
        suggestion: None,
    })?;
    check(parsed.as_sqlparser_expr(), schema)
}

/// Convert a Polars schema to our type schema.
pub fn schema_from_polars(polars_schema: &polars::prelude::Schema) -> Schema {
    let mut schema = std::collections::HashMap::with_capacity(polars_schema.len());
    for (name, dtype) in polars_schema.iter() {
        schema.insert(name.to_string(), polars_dtype_to_expr_type(dtype));
    }
    schema
}

/// Bundles the repeated type-checking parameters (schema, depth)
/// to keep recursive check_* signatures under the 5-parameter limit.
struct CheckFrame<'a> {
    schema: &'a Schema,
    depth: u32,
}

// ─── Internal ────────────────────────────────────────────────────────────────
