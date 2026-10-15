type AdapterValue = crate::adapters::AdapterValue;
type ExpressionError = crate::error::ExpressionError;
type ParsedExpr = crate::engine::ParsedExpr;
type Result<T> = crate::error::Result<T>;
type HashMap<K, V> = std::collections::HashMap<K, V>;

/// Extract a boolean from a validation result, returning a type error for non-boolean values.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "type rejection allocates a structured error on the pinned toolchain"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new domain value variants must fail compilation until boolean validation classifies them"
    )
)]
fn require_boolean(value: AdapterValue) -> Result<bool> {
    match value {
        AdapterValue::Boolean(b) => Ok(b),
        AdapterValue::Null
        | AdapterValue::Integer(_)
        | AdapterValue::Float(_)
        | AdapterValue::String(_)
        | AdapterValue::Date(_)
        | AdapterValue::DateTime(_)
        | AdapterValue::List(_) => Err(ExpressionError::TypeMismatch(
            "Validation expression must return boolean".to_string(),
        )),
    }
}

/// Convert a SQL LIKE pattern to an anchored regex while escaping regex metacharacters.
fn validation_like_pattern_to_regex(pattern: &str) -> String {
    let mut regex_pattern = String::from("^");
    for ch in pattern.chars() {
        match ch {
            '%' => regex_pattern.push_str(".*"),
            '_' => regex_pattern.push('.'),
            _ => regex_pattern.push_str(&regex::escape(&ch.to_string())),
        }
    }
    regex_pattern.push('$');
    regex_pattern
}

/// Bundles the repeated evaluation parameters (row data, context, recursion depth)
/// to keep recursive evaluate_* method signatures under the 5-parameter limit.
struct EvalFrame<'a> {
    row_data: &'a HashMap<String, AdapterValue>,
    context: Option<&'a ValidationContext>,
    depth: u32,
}

/// Tiger Style: fixed recursion bound for user-authored validation expressions.
pub const MAX_VALIDATION_EXPRESSION_DEPTH: u32 = 64;

const MAX_PRECOMPUTED_CONTEXT_VALUES: usize = 1_000;

/// Context for validation that holds pre-computed aggregate and window function results.
///
/// Aggregates and window functions require access to multiple rows, which doesn't fit
/// the row-by-row validation model. This context allows pre-computing these values
/// once and reusing them across all row validations.
///
/// # Example
/// ```ignore
/// let mut context = ValidationContext::new();
/// // Pre-compute SUM(amount) = 1000
/// context.set_aggregate("SUM(amount)", AdapterValue::Float(1000.0));
/// // Pre-compute ROW_NUMBER for each row
/// context.set_window_value("ROW_NUMBER() OVER (ORDER BY date)", 0, AdapterValue::Integer(1));
/// context.set_window_value("ROW_NUMBER() OVER (ORDER BY date)", 1, AdapterValue::Integer(2));
/// ```
#[derive(Debug, Clone, Default)]
pub struct ValidationContext {
    /// Pre-computed aggregate values, keyed by canonical expression string
    /// Example: "SUM(amount)" -> Float(1500.0)
    aggregate_values: HashMap<String, AdapterValue>,

    /// Pre-computed window function values, keyed by canonical expression and row index
    /// Example: "ROW_NUMBER() OVER (ORDER BY date)" -> {0: Int(1), 1: Int(2), ...}
    window_values: HashMap<String, HashMap<u32, AdapterValue>>,

    /// Current row index for window function lookups
    current_row_index: u32,
}

impl ValidationContext {
    /// Create a new empty validation context
    pub fn new() -> Self {
        Self::default()
    }

    /// Set a pre-computed aggregate value
    ///
    /// # Arguments
    /// * `key` - Canonical expression string (e.g., "SUM(amount)", "AVG(price)")
    /// * `value` - The pre-computed aggregate result
    pub fn set_aggregate(&mut self, key: impl Into<String>, value: AdapterValue) {
        self.aggregate_values.insert(key.into(), value);
    }

    /// Get a pre-computed aggregate value
    pub fn get_aggregate(&self, key: &str) -> Option<&AdapterValue> {
        self.aggregate_values.get(key)
    }

    /// Set a pre-computed window function value for a specific row
    ///
    /// # Arguments
    /// * `key` - Canonical window expression (e.g., "ROW_NUMBER() OVER (PARTITION BY dept)")
    /// * `row_index` - The row index this value applies to
    /// * `value` - The window function result for this row
    pub fn set_window_value(
        &mut self,
        key: impl Into<String>,
        row_index: u32,
        value: AdapterValue,
    ) {
        self.window_values
            .entry(key.into())
            .or_default()
            .insert(row_index, value);
    }

    /// Get a window function value for a specific row
    pub fn get_window_value(&self, key: &str, row_index: u32) -> Option<&AdapterValue> {
        self.window_values.get(key).and_then(|m| m.get(&row_index))
    }

    /// Set the current row index for window function lookups
    pub fn set_current_row(&mut self, index: u32) {
        self.current_row_index = index;
    }

    /// Get the current row index
    pub fn current_row(&self) -> u32 {
        self.current_row_index
    }

    /// Check if context has any aggregate or window values
    pub fn is_empty(&self) -> bool {
        self.aggregate_values.is_empty() && self.window_values.is_empty()
    }

    /// Generate a canonical key for an aggregate expression
    pub fn aggregate_key(func: &sqlparser::ast::Function) -> String {
        format!("{func}")
    }

    /// Generate a canonical key for a window expression
    pub fn window_key(func: &sqlparser::ast::Function) -> String {
        format!("{func}")
    }
}
