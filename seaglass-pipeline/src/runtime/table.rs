//! Backend-neutral runtime table values.
//!
//! This module is the functional core for the embedded runtime boundary. It
//! owns simple columnar table types so host callers do not need a compute
//! backend crate to pass data into or read data out of Seaglass.
//!
//! Tables produced by the default backend adapter keep the backend frame and
//! convert it to runtime values only when a caller reads column values, so
//! counts, names, previews, and backend round-trips stay cheap and lossless.

use polars::prelude::DataFrame;
use std::sync::{Arc, OnceLock};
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
#[derive(Clone)]
pub struct RuntimeTable {
    storage: RuntimeTableStorage,
    row_count: usize,
}

/// Owned runtime columns, or a backend frame converted on first value read.
#[derive(Clone)]
enum RuntimeTableStorage {
    Columns(Vec<RuntimeColumn>),
    Frame(Arc<FrameStorage>),
}

/// Backend frame plus its lazily materialized runtime columns.
///
/// Shared behind `Arc` so clones of one table reuse a single conversion.
struct FrameStorage {
    frame: DataFrame,
    columns: OnceLock<Vec<RuntimeColumn>>,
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

    /// Build a column from values converted by a backend adapter whose frame
    /// shape was already validated.
    pub(crate) fn from_converted_values(name: String, values: Vec<RuntimeValue>) -> Self {
        debug_assert_ne!(name.trim().len(), 0, "frame column names are validated");
        debug_assert!(values.len() <= MAX_RUNTIME_PUBLIC_COUNT);
        let data_type = infer_data_type(&values);
        Self {
            name,
            data_type,
            values,
        }
    }

    fn head(&self, row_count: usize) -> Self {
        debug_assert!(row_count <= self.value_count());
        let values = self.values[..row_count].to_vec();
        Self {
            name: self.name.clone(),
            data_type: infer_data_type(&values),
            values,
        }
    }

    fn display_values(&self) -> Vec<String> {
        self.values
            .iter()
            .map(RuntimeValue::as_display_text)
            .collect()
    }
}

impl RuntimeTable {
    /// Build a runtime table from columns.
    pub fn new(columns: Vec<RuntimeColumn>) -> Result<Self, RuntimeTableError> {
        let row_count = validate_table_shape(&columns)?;

        Ok(Self {
            storage: RuntimeTableStorage::Columns(columns),
            row_count,
        })
    }

    /// Build an empty runtime table.
    pub fn empty() -> Self {
        Self {
            storage: RuntimeTableStorage::Columns(Vec::new()),
            row_count: 0,
        }
    }

    /// Wrap a backend frame without converting its values.
    ///
    /// Runtime columns are materialized on the first value read.
    pub(crate) fn from_frame(frame: DataFrame) -> Result<Self, RuntimeTableError> {
        let row_count = validate_frame_shape(&frame)?;
        Ok(Self::from_validated_frame(frame, row_count))
    }

    fn from_validated_frame(frame: DataFrame, row_count: usize) -> Self {
        debug_assert!(row_count <= frame.height());
        Self {
            storage: RuntimeTableStorage::Frame(Arc::new(FrameStorage {
                frame,
                columns: OnceLock::new(),
            })),
            row_count,
        }
    }

    /// Backend frame backing this table, when it was built by a backend adapter.
    pub(crate) fn backing_frame(&self) -> Option<&DataFrame> {
        match &self.storage {
            RuntimeTableStorage::Columns(_) => None,
            RuntimeTableStorage::Frame(storage) => Some(&storage.frame),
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
        match &self.storage {
            RuntimeTableStorage::Columns(columns) => columns.len(),
            RuntimeTableStorage::Frame(storage) => storage.frame.width(),
        }
    }

    /// Whether the table has no rows.
    pub fn is_empty(&self) -> bool {
        self.row_count == 0
    }

    /// Table columns.
    ///
    /// Frame-backed tables convert every value on the first call; prefer
    /// [`RuntimeTable::head`] when only a preview is needed.
    pub fn columns(&self) -> &[RuntimeColumn] {
        match &self.storage {
            RuntimeTableStorage::Columns(columns) => columns,
            RuntimeTableStorage::Frame(storage) => storage.columns(),
        }
    }

    /// Table column names.
    pub fn column_names(&self) -> Vec<String> {
        match &self.storage {
            RuntimeTableStorage::Columns(columns) => columns
                .iter()
                .map(|column| column.name().to_string())
                .collect(),
            RuntimeTableStorage::Frame(storage) => storage
                .frame
                .get_column_names()
                .into_iter()
                .map(|name| name.to_string())
                .collect(),
        }
    }

    /// Column names paired with the logical type `columns()` would report.
    ///
    /// Frame-backed tables answer common scalar types from frame metadata
    /// without converting values.
    pub fn column_data_types(&self) -> Vec<(String, RuntimeDataType)> {
        match &self.storage {
            RuntimeTableStorage::Columns(columns) => column_data_types(columns),
            RuntimeTableStorage::Frame(storage) => storage.column_data_types(),
        }
    }

    /// Find one column by name.
    pub fn column(&self, name: &str) -> Result<&RuntimeColumn, RuntimeTableError> {
        if let RuntimeTableStorage::Frame(storage) = &self.storage {
            if storage.frame.get_column_index(name).is_none() {
                return Err(missing_column(name));
            }
        }
        self.columns()
            .iter()
            .find(|column| column.name() == name)
            .ok_or_else(|| missing_column(name))
    }

    /// Return display text for one column.
    pub fn column_display_values(&self, name: &str) -> Result<Vec<String>, RuntimeTableError> {
        if let RuntimeTableStorage::Frame(storage) = &self.storage {
            if storage.columns.get().is_none() {
                let column = storage
                    .frame
                    .column(name)
                    .map_err(|_| missing_column(name))?;
                let converted = crate::backend::polars::runtime_column_from_frame_column(column);
                return Ok(converted.display_values());
            }
        }
        Ok(self.column(name)?.display_values())
    }

    /// Return a table with at most `row_limit` leading rows.
    ///
    /// Frame-backed tables slice the backend frame without converting values,
    /// so previews only pay for the rows they read.
    pub fn head(&self, row_limit: usize) -> Self {
        let row_count = self.row_count.min(row_limit);
        match &self.storage {
            RuntimeTableStorage::Columns(columns) => Self {
                storage: RuntimeTableStorage::Columns(
                    columns
                        .iter()
                        .map(|column| column.head(row_count))
                        .collect(),
                ),
                row_count,
            },
            RuntimeTableStorage::Frame(storage) => {
                Self::from_validated_frame(storage.frame.head(Some(row_limit)), row_count)
            }
        }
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

impl core::fmt::Debug for RuntimeTable {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        // Same shape as the former derived output, whatever the storage.
        let columns = match &self.storage {
            RuntimeTableStorage::Columns(columns) => columns.as_slice(),
            RuntimeTableStorage::Frame(storage) => storage.columns(),
        };
        formatter
            .debug_struct("RuntimeTable")
            .field("columns", &columns)
            .field("row_count", &self.row_count)
            .finish()
    }
}

impl PartialEq for RuntimeTable {
    fn eq(&self, other: &Self) -> bool {
        if let (RuntimeTableStorage::Frame(left), RuntimeTableStorage::Frame(right)) =
            (&self.storage, &other.storage)
        {
            if Arc::ptr_eq(left, right) {
                return true;
            }
        }
        self.row_count == other.row_count && self.columns() == other.columns()
    }
}

impl FrameStorage {
    fn columns(&self) -> &[RuntimeColumn] {
        self.columns
            .get_or_init(|| crate::backend::polars::runtime_columns_from_frame(&self.frame))
    }

    fn column_data_types(&self) -> Vec<(String, RuntimeDataType)> {
        if let Some(columns) = self.columns.get() {
            return column_data_types(columns);
        }
        self.frame
            .columns()
            .iter()
            .map(|column| {
                (
                    column.name().to_string(),
                    crate::backend::polars::runtime_data_type_from_frame_column(column),
                )
            })
            .collect()
    }
}

fn column_data_types(columns: &[RuntimeColumn]) -> Vec<(String, RuntimeDataType)> {
    columns
        .iter()
        .map(|column| (column.name().to_string(), column.data_type()))
        .collect()
}

fn missing_column(name: &str) -> RuntimeTableError {
    RuntimeTableError::MissingColumn {
        column: name.to_string(),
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

/// Apply the checks eager column conversion enforced, without reading values.
///
/// Polars already guarantees unique names and equal column lengths. A frame
/// without columns reports zero rows, matching an empty column list.
fn validate_frame_shape(frame: &DataFrame) -> Result<usize, RuntimeTableError> {
    validate_public_count(RuntimeTableCountAxis::Columns, frame.width())?;
    if frame
        .columns()
        .iter()
        .any(|column| column.name().trim().is_empty())
    {
        return Err(RuntimeTableError::EmptyColumnName);
    }
    let row_count = if frame.width() == 0 {
        0
    } else {
        frame.height()
    };
    validate_public_count(RuntimeTableCountAxis::Rows, row_count)?;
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
