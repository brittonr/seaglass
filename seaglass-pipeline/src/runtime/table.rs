//! Backend-neutral runtime table values.
//!
//! This module is the functional core for the embedded runtime boundary. It
//! owns simple columnar table types so host callers do not need a compute
//! backend crate to pass data into or read data out of Seaglass.

use thiserror::Error;

/// Largest row or column count exposed by the stable runtime table API.
pub const MAX_RUNTIME_PUBLIC_COUNT: usize = u32::MAX as usize;

/// Runtime table count axis used in count-bound diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeTableCountAxis {
    /// Row count axis.
    Rows,
    /// Column count axis.
    Columns,
}

impl core::fmt::Display for RuntimeTableCountAxis {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Rows => formatter.write_str("row"),
            Self::Columns => formatter.write_str("column"),
        }
    }
}

/// Backend-neutral scalar type used by runtime boundary tables.
#[derive(Debug, Clone, PartialEq)]
pub enum RuntimeValue {
    /// Missing value.
    Null,
    /// Boolean value.
    Boolean(bool),
    /// Signed integer value.
    Integer(i64),
    /// Floating-point value.
    Float(f64),
    /// UTF-8 string value.
    Text(String),
}

/// Backend-neutral logical column type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeDataType {
    /// Column contains only missing values.
    Null,
    /// Boolean column.
    Boolean,
    /// Signed integer column.
    Integer,
    /// Floating-point column.
    Float,
    /// UTF-8 string column.
    Text,
}

/// Error produced by runtime table construction or access.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum RuntimeTableError {
    /// Column names must be non-empty.
    #[error("runtime table column name cannot be empty")]
    EmptyColumnName,
    /// All columns in one table must have the same row count.
    #[error("runtime table column '{column}' has {actual} rows but expected {expected}")]
    ColumnLengthMismatch {
        /// Column with invalid length.
        column: String,
        /// Expected table row count.
        expected: usize,
        /// Actual column row count.
        actual: usize,
    },
    /// Column names must be unique.
    #[error("runtime table column '{column}' is duplicated")]
    DuplicateColumnName {
        /// Duplicate column name.
        column: String,
    },
    /// Public row and column counts must fit the stable runtime API.
    #[error("runtime table {axis} count {count} exceeds supported maximum {max}")]
    PublicCountOutOfRange {
        /// Count axis.
        axis: RuntimeTableCountAxis,
        /// Observed count.
        count: usize,
        /// Supported maximum count.
        max: usize,
    },
    /// Requested column was not present.
    #[error("runtime table column '{column}' does not exist")]
    MissingColumn {
        /// Missing column name.
        column: String,
    },
    /// Backend adapter could not convert this table.
    #[error("runtime table backend conversion failed: {reason}")]
    BackendConversion {
        /// Conversion failure reason.
        reason: String,
    },
}

/// One backend-neutral runtime column.
#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeColumn {
    name: String,
    data_type: RuntimeDataType,
    values: Vec<RuntimeValue>,
}

/// Backend-neutral runtime table.
#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeTable {
    columns: Vec<RuntimeColumn>,
    row_count: usize,
}

/// Arrow-shaped interchange payload for boundary adapters.
///
/// This type deliberately carries Seaglass-owned values. It models a columnar
/// Arrow batch at the runtime boundary without selecting an Arrow compute
/// backend.
#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeArrowTable {
    table: RuntimeTable,
}

fn runtime_public_count(value_count: usize) -> u32 {
    match u32::try_from(value_count) {
        Ok(value_count_u32) => value_count_u32,
        Err(_) => u32::MAX,
    }
}

fn validate_public_count(
    axis: RuntimeTableCountAxis,
    count: usize,
) -> Result<(), RuntimeTableError> {
    if count <= MAX_RUNTIME_PUBLIC_COUNT {
        return Ok(());
    }

    Err(RuntimeTableError::PublicCountOutOfRange {
        axis,
        count,
        max: MAX_RUNTIME_PUBLIC_COUNT,
    })
}

impl RuntimeValue {
    /// Convert value to text for display and test assertions.
    pub fn as_display_text(&self) -> String {
        match self {
            Self::Null => String::new(),
            Self::Boolean(value) => value.to_string(),
            Self::Integer(value) => value.to_string(),
            Self::Float(value) => value.to_string(),
            Self::Text(value) => value.clone(),
        }
    }

    fn data_type(&self) -> RuntimeDataType {
        match self {
            Self::Null => RuntimeDataType::Null,
            Self::Boolean(_) => RuntimeDataType::Boolean,
            Self::Integer(_) => RuntimeDataType::Integer,
            Self::Float(_) => RuntimeDataType::Float,
            Self::Text(_) => RuntimeDataType::Text,
        }
    }
}

impl From<&str> for RuntimeValue {
    fn from(value: &str) -> Self {
        Self::Text(value.to_string())
    }
}

impl From<String> for RuntimeValue {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<i64> for RuntimeValue {
    fn from(value: i64) -> Self {
        Self::Integer(value)
    }
}

impl From<i32> for RuntimeValue {
    fn from(value: i32) -> Self {
        Self::Integer(i64::from(value))
    }
}

impl From<f64> for RuntimeValue {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

impl From<bool> for RuntimeValue {
    fn from(value: bool) -> Self {
        Self::Boolean(value)
    }
}

impl RuntimeColumn {
    /// Build a runtime column from explicit values.
    pub fn new(
        name: impl Into<String>,
        values: Vec<RuntimeValue>,
    ) -> Result<Self, RuntimeTableError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(RuntimeTableError::EmptyColumnName);
        }
        validate_public_count(RuntimeTableCountAxis::Rows, values.len())?;

        let data_type = infer_data_type(&values);
        Ok(Self {
            name,
            data_type,
            values,
        })
    }

    /// Build a text column.
    pub fn text<I, S>(name: impl Into<String>, values: I) -> Result<Self, RuntimeTableError>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let values = values
            .into_iter()
            .map(|value| RuntimeValue::Text(value.into()))
            .collect();
        Self::new(name, values)
    }

    /// Build an integer column.
    pub fn integers<I>(name: impl Into<String>, values: I) -> Result<Self, RuntimeTableError>
    where
        I: IntoIterator<Item = i64>,
    {
        let values = values.into_iter().map(RuntimeValue::Integer).collect();
        Self::new(name, values)
    }

    /// Build a floating-point column.
    pub fn floats<I>(name: impl Into<String>, values: I) -> Result<Self, RuntimeTableError>
    where
        I: IntoIterator<Item = f64>,
    {
        let values = values.into_iter().map(RuntimeValue::Float).collect();
        Self::new(name, values)
    }

    /// Build a boolean column.
    pub fn booleans<I>(name: impl Into<String>, values: I) -> Result<Self, RuntimeTableError>
    where
        I: IntoIterator<Item = bool>,
    {
        let values = values.into_iter().map(RuntimeValue::Boolean).collect();
        Self::new(name, values)
    }

    /// Column name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Column logical type.
    pub fn data_type(&self) -> RuntimeDataType {
        self.data_type
    }

    /// Column values.
    pub fn values(&self) -> &[RuntimeValue] {
        &self.values
    }

    /// Column row count.
    pub fn len(&self) -> u32 {
        runtime_public_count(self.value_count())
    }

    /// Whether the column has no values.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    fn value_count(&self) -> usize {
        self.values.len()
    }
}

impl RuntimeTable {
    /// Build a runtime table from columns.
    pub fn new(columns: Vec<RuntimeColumn>) -> Result<Self, RuntimeTableError> {
        let row_count = validate_table_shape(&columns)?;

        Ok(Self { columns, row_count })
    }

    /// Build an empty runtime table.
    pub fn empty() -> Self {
        Self {
            columns: Vec::new(),
            row_count: 0,
        }
    }

    /// Table row count.
    pub fn row_count(&self) -> u32 {
        runtime_public_count(self.row_count)
    }

    /// Table column count.
    pub fn column_count(&self) -> u32 {
        runtime_public_count(self.column_count_usize())
    }

    pub(crate) fn row_count_usize(&self) -> usize {
        self.row_count
    }

    pub(crate) fn column_count_usize(&self) -> usize {
        self.columns.len()
    }

    /// Whether the table has no rows.
    pub fn is_empty(&self) -> bool {
        self.row_count == 0
    }

    /// Table columns.
    pub fn columns(&self) -> &[RuntimeColumn] {
        &self.columns
    }

    /// Table column names.
    pub fn column_names(&self) -> Vec<String> {
        self.columns
            .iter()
            .map(|column| column.name().to_string())
            .collect()
    }

    /// Find one column by name.
    pub fn column(&self, name: &str) -> Result<&RuntimeColumn, RuntimeTableError> {
        self.columns
            .iter()
            .find(|column| column.name() == name)
            .ok_or_else(|| RuntimeTableError::MissingColumn {
                column: name.to_string(),
            })
    }

    /// Return display text for one column.
    pub fn column_display_values(&self, name: &str) -> Result<Vec<String>, RuntimeTableError> {
        Ok(self
            .column(name)?
            .values()
            .iter()
            .map(RuntimeValue::as_display_text)
            .collect())
    }

    /// Convert table to Arrow-shaped interchange payload.
    pub fn to_arrow_interchange(&self) -> RuntimeArrowTable {
        RuntimeArrowTable {
            table: self.clone(),
        }
    }

    /// Convert Arrow-shaped interchange payload back to a runtime table.
    pub fn from_arrow_interchange(table: RuntimeArrowTable) -> Self {
        table.into_table()
    }
}

impl RuntimeArrowTable {
    /// Return column names in this Arrow-shaped batch.
    pub fn column_names(&self) -> Vec<String> {
        self.table.column_names()
    }

    /// Return row count in this Arrow-shaped batch.
    pub fn row_count(&self) -> u32 {
        self.table.row_count()
    }

    /// Consume the payload into a runtime table.
    pub fn into_table(self) -> RuntimeTable {
        self.table
    }
}

fn validate_table_shape(columns: &[RuntimeColumn]) -> Result<usize, RuntimeTableError> {
    validate_public_count(RuntimeTableCountAxis::Columns, columns.len())?;
    let row_count = columns.first().map_or(0, RuntimeColumn::value_count);
    validate_public_count(RuntimeTableCountAxis::Rows, row_count)?;

    let mut names = std::collections::HashSet::with_capacity(columns.len());
    for column in columns {
        if !names.insert(column.name()) {
            return Err(RuntimeTableError::DuplicateColumnName {
                column: column.name().to_string(),
            });
        }
        if column.value_count() != row_count {
            return Err(RuntimeTableError::ColumnLengthMismatch {
                column: column.name().to_string(),
                expected: row_count,
                actual: column.value_count(),
            });
        }
    }

    Ok(row_count)
}

fn infer_data_type(values: &[RuntimeValue]) -> RuntimeDataType {
    let mut data_type = RuntimeDataType::Null;
    for value in values {
        data_type = merge_data_type(data_type, value.data_type());
    }
    data_type
}

fn merge_data_type(current: RuntimeDataType, next: RuntimeDataType) -> RuntimeDataType {
    match (current, next) {
        (RuntimeDataType::Null, next) => next,
        (current, RuntimeDataType::Null) => current,
        (RuntimeDataType::Integer, RuntimeDataType::Float)
        | (RuntimeDataType::Float, RuntimeDataType::Integer) => RuntimeDataType::Float,
        (current, next) if current == next => current,
        _ => RuntimeDataType::Text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_accepts_equal_length_columns() {
        let names = RuntimeColumn::text("name", ["alice", "bob"]).unwrap();
        let ages = RuntimeColumn::integers("age", [30, 40]).unwrap();
        let table = RuntimeTable::new(vec![names, ages]).unwrap();

        assert_eq!(table.row_count(), 2);
        assert_eq!(table.column_count(), 2);
        assert_eq!(table.column_names(), vec!["name", "age"]);
        assert_eq!(
            table.column_display_values("name").unwrap(),
            vec!["alice", "bob"]
        );
    }

    #[test]
    fn table_rejects_unequal_length_columns() {
        let names = RuntimeColumn::text("name", ["alice", "bob"]).unwrap();
        let ages = RuntimeColumn::integers("age", [30]).unwrap();
        let error = RuntimeTable::new(vec![names, ages]).unwrap_err();

        assert!(matches!(
            error,
            RuntimeTableError::ColumnLengthMismatch { .. }
        ));
    }

    #[test]
    fn table_rejects_duplicate_column_names() {
        let first = RuntimeColumn::text("name", ["alice"]).unwrap();
        let second = RuntimeColumn::text("name", ["bob"]).unwrap();
        let error = RuntimeTable::new(vec![first, second]).unwrap_err();

        assert_eq!(
            error,
            RuntimeTableError::DuplicateColumnName {
                column: "name".to_string(),
            }
        );
    }

    #[test]
    fn table_count_bound_failure_is_structured() {
        const COUNT_OVER_BOUND_DELTA: usize = 1;
        let error = validate_public_count(
            RuntimeTableCountAxis::Rows,
            MAX_RUNTIME_PUBLIC_COUNT + COUNT_OVER_BOUND_DELTA,
        )
        .expect_err("out-of-range public counts should fail closed");

        assert_eq!(
            error,
            RuntimeTableError::PublicCountOutOfRange {
                axis: RuntimeTableCountAxis::Rows,
                count: MAX_RUNTIME_PUBLIC_COUNT + COUNT_OVER_BOUND_DELTA,
                max: MAX_RUNTIME_PUBLIC_COUNT,
            }
        );
    }
}
