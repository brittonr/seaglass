//! TypedParam and ParsedParams — validated, typed transformation parameters.
//!
//! `ParsedParams` is constructed only through `parse_params_from_metadata()` or
//! a transformation's `parse_params()` method. Once constructed, all values are
//! guaranteed to satisfy their parameter definitions.

use super::ColumnRef;
use std::collections::HashMap;

/// Error returned by fallible accessors on parsed transformation parameters.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TypedParamAccessError {
    /// The requested required parameter is absent from the parsed map.
    #[error("missing parsed parameter '{name}'")]
    Missing { name: String },
    /// The requested parameter exists but has a different parsed type.
    #[error("parsed parameter '{name}' expected {expected}, got {actual}")]
    TypeMismatch {
        name: String,
        expected: &'static str,
        actual: &'static str,
    },
}

impl TypedParamAccessError {
    fn missing(name: &str) -> Self {
        Self::Missing {
            name: name.to_string(),
        }
    }

    fn type_mismatch(name: &str, expected: &'static str, actual: &'static str) -> Self {
        Self::TypeMismatch {
            name: name.to_string(),
            expected,
            actual,
        }
    }
}

/// A parameter value that has been parsed from its string representation.
#[derive(Debug, Clone, PartialEq)]
pub enum TypedParam {
    /// A plain text value.
    Text(String),
    /// A parsed integer value.
    Integer(i64),
    /// A parsed floating-point value.
    Float(f64),
    /// A parsed boolean value.
    Boolean(bool),
    /// A validated column reference.
    Column(ColumnRef),
    /// A validated regex pattern string (compilable by the regex crate).
    Regex(String),
    /// A validated date format string.
    DateFormat(String),
    /// A parsed JSON value (for complex structured parameters).
    Json(serde_json::Value),
    /// A list of validated column references.
    Columns(Vec<ColumnRef>),
}

impl TypedParam {
    const fn type_name(&self) -> &'static str {
        match self {
            Self::Text(_) => "Text",
            Self::Integer(_) => "Integer",
            Self::Float(_) => "Float",
            Self::Boolean(_) => "Boolean",
            Self::Column(_) => "Column",
            Self::Regex(_) => "Regex",
            Self::DateFormat(_) => "DateFormat",
            Self::Json(_) => "Json",
            Self::Columns(_) => "Columns",
        }
    }
}

/// A validated, typed parameter set.
///
/// Constructed only through parsing functions. Each key maps to a `TypedParam`
/// that has been validated against the transformation's `ParameterDef` specs.
///
/// Panic accessors (`text`, `integer`, etc.) are explicit invariant assertions
/// for code that just constructed params through parser-owned validation.
/// Production paths that can observe stale/user-edited/config-drifted maps
/// should use `try_*` accessors and propagate `TypedParamAccessError`.
#[derive(Debug, Clone)]
pub struct ParsedParams {
    inner: HashMap<String, TypedParam>,
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::no_panic,
        reason = "typed accessors assert parser-established invariants on validated params"
    )
)]
impl ParsedParams {
    /// Create a new ParsedParams from a pre-validated map.
    pub(crate) fn new(inner: HashMap<String, TypedParam>) -> Self {
        Self { inner }
    }

    /// Fallibly get a required text parameter.
    pub fn try_text(&self, name: &str) -> Result<&str, TypedParamAccessError> {
        match self.inner.get(name) {
            Some(TypedParam::Text(s)) => Ok(s.as_str()),
            Some(other) => Err(TypedParamAccessError::type_mismatch(
                name,
                "Text",
                other.type_name(),
            )),
            None => Err(TypedParamAccessError::missing(name)),
        }
    }

    /// Fallibly get a required integer parameter.
    pub fn try_integer(&self, name: &str) -> Result<i64, TypedParamAccessError> {
        match self.inner.get(name) {
            Some(TypedParam::Integer(v)) => Ok(*v),
            Some(other) => Err(TypedParamAccessError::type_mismatch(
                name,
                "Integer",
                other.type_name(),
            )),
            None => Err(TypedParamAccessError::missing(name)),
        }
    }

    /// Fallibly get a required float parameter.
    pub fn try_float(&self, name: &str) -> Result<f64, TypedParamAccessError> {
        match self.inner.get(name) {
            Some(TypedParam::Float(v)) => Ok(*v),
            Some(other) => Err(TypedParamAccessError::type_mismatch(
                name,
                "Float",
                other.type_name(),
            )),
            None => Err(TypedParamAccessError::missing(name)),
        }
    }

    /// Fallibly get a required boolean parameter.
    pub fn try_boolean(&self, name: &str) -> Result<bool, TypedParamAccessError> {
        match self.inner.get(name) {
            Some(TypedParam::Boolean(v)) => Ok(*v),
            Some(other) => Err(TypedParamAccessError::type_mismatch(
                name,
                "Boolean",
                other.type_name(),
            )),
            None => Err(TypedParamAccessError::missing(name)),
        }
    }

    /// Fallibly get a required column reference.
    pub fn try_column(&self, name: &str) -> Result<&ColumnRef, TypedParamAccessError> {
        match self.inner.get(name) {
            Some(TypedParam::Column(column)) => Ok(column),
            Some(other) => Err(TypedParamAccessError::type_mismatch(
                name,
                "Column",
                other.type_name(),
            )),
            None => Err(TypedParamAccessError::missing(name)),
        }
    }

    /// Fallibly get a required list of column references.
    pub fn try_columns(&self, name: &str) -> Result<&[ColumnRef], TypedParamAccessError> {
        match self.inner.get(name) {
            Some(TypedParam::Columns(columns)) => Ok(columns.as_slice()),
            Some(other) => Err(TypedParamAccessError::type_mismatch(
                name,
                "Columns",
                other.type_name(),
            )),
            None => Err(TypedParamAccessError::missing(name)),
        }
    }

    /// Fallibly get a required JSON parameter.
    pub fn try_json(&self, name: &str) -> Result<&serde_json::Value, TypedParamAccessError> {
        match self.inner.get(name) {
            Some(TypedParam::Json(value)) => Ok(value),
            Some(other) => Err(TypedParamAccessError::type_mismatch(
                name,
                "Json",
                other.type_name(),
            )),
            None => Err(TypedParamAccessError::missing(name)),
        }
    }

    /// Get a required text parameter.
    ///
    /// # Panics
    /// Panics if the key is missing or has a non-text type.
    pub fn text(&self, name: &str) -> &str {
        match self.inner.get(name) {
            Some(TypedParam::Text(s)) => s.as_str(),
            Some(other) => panic!(
                "ParsedParams invariant violation: expected Text for '{name}', got {other:?}"
            ),
            None => panic!("ParsedParams invariant violation: missing key '{name}'"),
        }
    }

    /// Get an optional text parameter.
    pub fn text_opt(&self, name: &str) -> Option<&str> {
        match self.inner.get(name) {
            Some(TypedParam::Text(s)) => Some(s.as_str()),
            Some(
                TypedParam::Integer(_)
                | TypedParam::Float(_)
                | TypedParam::Boolean(_)
                | TypedParam::Column(_)
                | TypedParam::Regex(_)
                | TypedParam::DateFormat(_)
                | TypedParam::Json(_)
                | TypedParam::Columns(_),
            )
            | None => None,
        }
    }

    /// Get a required integer parameter.
    ///
    /// # Panics
    /// Panics if the key is missing or has a non-integer type.
    pub fn integer(&self, name: &str) -> i64 {
        match self.inner.get(name) {
            Some(TypedParam::Integer(v)) => *v,
            Some(other) => panic!(
                "ParsedParams invariant violation: expected Integer for '{name}', got {other:?}"
            ),
            None => panic!("ParsedParams invariant violation: missing key '{name}'"),
        }
    }

    /// Get an optional integer with a default.
    pub fn integer_or(&self, name: &str, default: i64) -> i64 {
        match self.inner.get(name) {
            Some(TypedParam::Integer(v)) => *v,
            Some(_) | None => default,
        }
    }

    /// Get a required float parameter.
    ///
    /// # Panics
    /// Panics if the key is missing or has a non-float type.
    pub fn float(&self, name: &str) -> f64 {
        match self.inner.get(name) {
            Some(TypedParam::Float(v)) => *v,
            Some(other) => panic!(
                "ParsedParams invariant violation: expected Float for '{name}', got {other:?}"
            ),
            None => panic!("ParsedParams invariant violation: missing key '{name}'"),
        }
    }

    /// Get an optional float with a default.
    pub fn float_or(&self, name: &str, default: f64) -> f64 {
        match self.inner.get(name) {
            Some(TypedParam::Float(v)) => *v,
            Some(_) | None => default,
        }
    }

    /// Get a required boolean parameter.
    ///
    /// # Panics
    /// Panics if the key is missing or has a non-boolean type.
    pub fn boolean(&self, name: &str) -> bool {
        match self.inner.get(name) {
            Some(TypedParam::Boolean(v)) => *v,
            Some(other) => panic!(
                "ParsedParams invariant violation: expected Boolean for '{name}', got {other:?}"
            ),
            None => panic!("ParsedParams invariant violation: missing key '{name}'"),
        }
    }

    /// Get an optional boolean with a default.
    pub fn boolean_or(&self, name: &str, default: bool) -> bool {
        match self.inner.get(name) {
            Some(TypedParam::Boolean(v)) => *v,
            Some(_) | None => default,
        }
    }

    /// Get a required column reference.
    ///
    /// # Panics
    /// Panics if the key is missing or has a non-column type.
    pub fn column(&self, name: &str) -> &ColumnRef {
        match self.inner.get(name) {
            Some(TypedParam::Column(c)) => c,
            Some(other) => panic!(
                "ParsedParams invariant violation: expected Column for '{name}', got {other:?}"
            ),
            None => panic!("ParsedParams invariant violation: missing key '{name}'"),
        }
    }

    /// Get an optional column reference.
    pub fn column_opt(&self, name: &str) -> Option<&ColumnRef> {
        match self.inner.get(name) {
            Some(TypedParam::Column(column)) => Some(column),
            Some(
                TypedParam::Text(_)
                | TypedParam::Integer(_)
                | TypedParam::Float(_)
                | TypedParam::Boolean(_)
                | TypedParam::Regex(_)
                | TypedParam::DateFormat(_)
                | TypedParam::Json(_)
                | TypedParam::Columns(_),
            )
            | None => None,
        }
    }

    /// Get a list of column references.
    ///
    /// # Panics
    /// Panics if the key is missing or has a non-columns type.
    pub fn columns(&self, name: &str) -> &[ColumnRef] {
        match self.inner.get(name) {
            Some(TypedParam::Columns(cols)) => cols.as_slice(),
            Some(other) => panic!(
                "ParsedParams invariant violation: expected Columns for '{name}', got {other:?}"
            ),
            None => panic!("ParsedParams invariant violation: missing key '{name}'"),
        }
    }

    /// Get a JSON value.
    ///
    /// # Panics
    /// Panics if the key is missing or has a non-json type.
    pub fn json(&self, name: &str) -> &serde_json::Value {
        match self.inner.get(name) {
            Some(TypedParam::Json(v)) => v,
            Some(other) => panic!(
                "ParsedParams invariant violation: expected Json for '{name}', got {other:?}"
            ),
            None => panic!("ParsedParams invariant violation: missing key '{name}'"),
        }
    }

    /// Get an optional JSON value.
    pub fn json_opt(&self, name: &str) -> Option<&serde_json::Value> {
        match self.inner.get(name) {
            Some(TypedParam::Json(value)) => Some(value),
            Some(
                TypedParam::Text(_)
                | TypedParam::Integer(_)
                | TypedParam::Float(_)
                | TypedParam::Boolean(_)
                | TypedParam::Column(_)
                | TypedParam::Regex(_)
                | TypedParam::DateFormat(_)
                | TypedParam::Columns(_),
            )
            | None => None,
        }
    }

    /// Check if a parameter exists.
    pub fn contains(&self, name: &str) -> bool {
        self.inner.contains_key(name)
    }

    /// Get the raw TypedParam for a key.
    pub fn get(&self, name: &str) -> Option<&TypedParam> {
        self.inner.get(name)
    }

    /// Number of parameters.
    pub fn len(&self) -> u32 {
        self.inner.len() as u32
    }

    /// Whether the parameter set is empty.
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed_params() -> ParsedParams {
        ParsedParams::new(HashMap::from([
            ("name".to_string(), TypedParam::Text("orders".to_string())),
            ("count".to_string(), TypedParam::Integer(7)),
            ("ratio".to_string(), TypedParam::Float(1.5)),
            ("enabled".to_string(), TypedParam::Boolean(true)),
            (
                "column".to_string(),
                TypedParam::Column(ColumnRef::new("customer_id").expect("column ref")),
            ),
            (
                "columns".to_string(),
                TypedParam::Columns(vec![ColumnRef::new("a").expect("column ref")]),
            ),
            (
                "payload".to_string(),
                TypedParam::Json(serde_json::json!({"kind": "demo"})),
            ),
        ]))
    }

    #[test]
    fn fallible_accessors_return_typed_values() {
        let params = parsed_params();

        assert_eq!(params.try_text("name"), Ok("orders"));
        assert_eq!(params.try_integer("count"), Ok(7));
        assert_eq!(params.try_float("ratio"), Ok(1.5));
        assert_eq!(params.try_boolean("enabled"), Ok(true));
        assert_eq!(
            params.try_column("column").expect("column").as_str(),
            "customer_id"
        );
        assert_eq!(
            params.try_columns("columns").expect("columns")[0].as_str(),
            "a"
        );
        assert_eq!(
            params.try_json("payload").expect("json")["kind"],
            serde_json::json!("demo")
        );
    }

    #[test]
    fn fallible_accessors_report_missing_key() {
        let params = parsed_params();

        let error = params.try_text("missing").expect_err("missing key");

        assert_eq!(
            error,
            TypedParamAccessError::Missing {
                name: "missing".to_string()
            }
        );
    }

    #[test]
    fn fallible_accessors_report_type_mismatch() {
        let params = parsed_params();

        let error = params.try_integer("name").expect_err("type mismatch");

        assert_eq!(
            error,
            TypedParamAccessError::TypeMismatch {
                name: "name".to_string(),
                expected: "Integer",
                actual: "Text",
            }
        );
    }
}
