//! Backend-neutral runtime request/result ports.
//!
//! These functions consume completed runtime facts and return deterministic
//! planning decisions without executing pipelines or touching backend tables.

mod format;

pub use format::render_runtime_table_csv;

/// Largest row count a runtime table export plan may expose through the public API.
pub const MAX_RUNTIME_EXPORT_ROW_COUNT: u64 = 4_294_967_295;

/// Largest column count a runtime table export plan may expose through the public API.
#[cfg(target_pointer_width = "64")]
pub const MAX_RUNTIME_EXPORT_COLUMN_COUNT: usize = 4_294_967_295;

/// Largest column count a runtime table export plan may expose through the public API.
#[cfg(target_pointer_width = "32")]
pub const MAX_RUNTIME_EXPORT_COLUMN_COUNT: usize = usize::MAX;

const BYTES_PER_MIB: usize = 1_048_576;
const MAX_RUNTIME_EXPORT_PAYLOAD_MIB: usize = 64;
/// Largest serialized payload emitted by the backend-neutral runtime writer.
pub const MAX_RUNTIME_EXPORT_PAYLOAD_BYTES: usize =
    MAX_RUNTIME_EXPORT_PAYLOAD_MIB.saturating_mul(BYTES_PER_MIB);

const ROW_COUNT_FIELD: &str = "row_count";
const COLUMN_COUNT_FIELD: &str = "column_count";
const COLUMN_NAMES_FIELD: &str = "column_names";

/// Backend-neutral facts needed to plan a table export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeTableExportFacts {
    pub row_count: u64,
    pub column_names: Vec<String>,
}

impl RuntimeTableExportFacts {
    /// Build export facts directly from backend-neutral contract values.
    pub fn new(row_count: u64, column_names: Vec<String>) -> Self {
        Self {
            row_count,
            column_names,
        }
    }

    /// Build export facts from a backend-neutral runtime table.
    pub fn from_table(table: &crate::RuntimeTable) -> Self {
        Self::new(u64::from(table.row_count()), table.column_names())
    }
}

/// Deterministic table export plan consumed by adapter shells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeTableExportPlan {
    pub row_count: u64,
    pub column_count: u32,
    pub column_names: Vec<String>,
}

/// Structured failures for backend-neutral runtime planning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimePortError {
    MissingColumns,
    EmptyColumnName,
    DuplicateColumnName {
        column: String,
    },
    EscapedHeaderCollision {
        index: u64,
    },
    RowCountOutOfRange {
        count: u64,
        max: u64,
    },
    ColumnCountOutOfRange {
        count: usize,
        max: usize,
    },
    PlanTableMismatch {
        field: &'static str,
        plan_value: String,
        table_value: String,
    },
    PayloadTooLarge {
        bytes: usize,
        max: usize,
    },
}

impl core::fmt::Display for RuntimePortError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::MissingColumns => {
                formatter.write_str("runtime table export requires at least one column")
            }
            Self::EmptyColumnName => {
                formatter.write_str("runtime table export column name cannot be empty")
            }
            Self::DuplicateColumnName { column } => {
                write!(
                    formatter,
                    "runtime table export column '{column}' is duplicated"
                )
            }
            Self::EscapedHeaderCollision { index } => {
                write!(
                    formatter,
                    "runtime CSV escaped header collision at column index {index}"
                )
            }
            Self::RowCountOutOfRange { count, max } => write!(
                formatter,
                "runtime table export row count {count} exceeds supported maximum {max}"
            ),
            Self::ColumnCountOutOfRange { count, max } => write!(
                formatter,
                "runtime table export column count {count} exceeds supported maximum {max}"
            ),
            Self::PlanTableMismatch {
                field,
                plan_value,
                table_value,
            } => write!(
                formatter,
                "runtime table export plan {field}={plan_value} does not match table {field}={table_value}"
            ),
            Self::PayloadTooLarge { bytes, max } => write!(
                formatter,
                "runtime table export payload size {bytes} exceeds supported maximum {max}"
            ),
        }
    }
}

impl std::error::Error for RuntimePortError {}

/// Plan a table export from backend-neutral facts.
pub fn plan_table_export(
    facts: RuntimeTableExportFacts,
) -> Result<RuntimeTableExportPlan, RuntimePortError> {
    validate_row_count(facts.row_count)?;
    let column_count = validate_column_names(&facts.column_names)?;

    Ok(RuntimeTableExportPlan {
        row_count: facts.row_count,
        column_count,
        column_names: facts.column_names,
    })
}

/// Validate that an adapter-owned table still matches its backend-neutral export plan.
pub fn validate_export_plan_matches_table(
    plan: &RuntimeTableExportPlan,
    table: &crate::RuntimeTable,
) -> Result<(), RuntimePortError> {
    debug_assert!(plan.column_names.len() <= MAX_RUNTIME_EXPORT_COLUMN_COUNT);
    debug_assert!(plan.row_count <= MAX_RUNTIME_EXPORT_ROW_COUNT);
    let table_row_count = u64::from(table.row_count());
    if plan.row_count != table_row_count {
        return Err(RuntimePortError::PlanTableMismatch {
            field: ROW_COUNT_FIELD,
            plan_value: plan.row_count.to_string(),
            table_value: table_row_count.to_string(),
        });
    }

    let table_column_count = table.column_count();
    if plan.column_count != table_column_count {
        return Err(RuntimePortError::PlanTableMismatch {
            field: COLUMN_COUNT_FIELD,
            plan_value: plan.column_count.to_string(),
            table_value: table_column_count.to_string(),
        });
    }

    let table_column_names = table.column_names();
    if plan.column_names != table_column_names {
        return Err(RuntimePortError::PlanTableMismatch {
            field: COLUMN_NAMES_FIELD,
            plan_value: format!("{:?}", plan.column_names),
            table_value: format!("{:?}", table_column_names),
        });
    }

    Ok(())
}

const fn validate_row_count(row_count: u64) -> Result<(), RuntimePortError> {
    if row_count <= MAX_RUNTIME_EXPORT_ROW_COUNT {
        return Ok(());
    }

    Err(RuntimePortError::RowCountOutOfRange {
        count: row_count,
        max: MAX_RUNTIME_EXPORT_ROW_COUNT,
    })
}

fn validate_column_names(column_names: &[String]) -> Result<u32, RuntimePortError> {
    if column_names.is_empty() {
        return Err(RuntimePortError::MissingColumns);
    }
    let column_count = validate_column_count(column_names.len())?;

    let mut names = std::collections::HashSet::with_capacity(column_names.len());
    for column_name in column_names {
        if column_name.trim().is_empty() {
            return Err(RuntimePortError::EmptyColumnName);
        }
        if !names.insert(column_name.as_str()) {
            return Err(RuntimePortError::DuplicateColumnName {
                column: column_name.clone(),
            });
        }
    }

    Ok(column_count)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "u32::try_from is not a const fn on the workspace Rust toolchain"
    )
)]
fn validate_column_count(column_count: usize) -> Result<u32, RuntimePortError> {
    if column_count > MAX_RUNTIME_EXPORT_COLUMN_COUNT {
        return Err(RuntimePortError::ColumnCountOutOfRange {
            count: column_count,
            max: MAX_RUNTIME_EXPORT_COLUMN_COUNT,
        });
    }

    match u32::try_from(column_count) {
        Ok(count) => Ok(count),
        Err(_) => Err(RuntimePortError::ColumnCountOutOfRange {
            count: column_count,
            max: MAX_RUNTIME_EXPORT_COLUMN_COUNT,
        }),
    }
}

#[cfg(test)]
mod tests;
