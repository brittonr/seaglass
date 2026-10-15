//! Backend-neutral runtime request/result ports.
//!
//! These functions consume completed runtime facts and return deterministic
//! planning decisions without executing pipelines or touching backend tables.

/// Largest row count a runtime table export plan may expose through the public API.
pub const MAX_RUNTIME_EXPORT_ROW_COUNT: u64 = u32::MAX as u64;

/// Largest column count a runtime table export plan may expose through the public API.
pub const MAX_RUNTIME_EXPORT_COLUMN_COUNT: usize = u32::MAX as usize;

const BYTES_PER_MIB: usize = 1_048_576;
const MAX_RUNTIME_EXPORT_PAYLOAD_MIB: usize = 64;
/// Largest serialized payload emitted by the backend-neutral runtime writer.
pub const MAX_RUNTIME_EXPORT_PAYLOAD_BYTES: usize =
    MAX_RUNTIME_EXPORT_PAYLOAD_MIB.saturating_mul(BYTES_PER_MIB);
const CSV_DELIMITER: char = ',';
const CSV_QUOTE: char = '"';
const CSV_LINE_FEED: char = '\n';
const CSV_CARRIAGE_RETURN: char = '\r';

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
    let table_row_count = u64::from(table.row_count());
    if plan.row_count != table_row_count {
        return Err(plan_table_mismatch(
            ROW_COUNT_FIELD,
            plan.row_count.to_string(),
            table_row_count.to_string(),
        ));
    }

    let table_column_count = table.column_count();
    if plan.column_count != table_column_count {
        return Err(plan_table_mismatch(
            COLUMN_COUNT_FIELD,
            plan.column_count.to_string(),
            table_column_count.to_string(),
        ));
    }

    let table_column_names = table.column_names();
    if plan.column_names != table_column_names {
        return Err(plan_table_mismatch(
            COLUMN_NAMES_FIELD,
            format!("{:?}", plan.column_names),
            format!("{:?}", table_column_names),
        ));
    }

    Ok(())
}

/// Functional core: serialize a planned runtime table as bounded CSV text.
pub fn render_runtime_table_csv(
    plan: &RuntimeTableExportPlan,
    table: &crate::RuntimeTable,
) -> Result<String, RuntimePortError> {
    render_runtime_table_csv_with_limit(plan, table, MAX_RUNTIME_EXPORT_PAYLOAD_BYTES)
}

fn render_runtime_table_csv_with_limit(
    plan: &RuntimeTableExportPlan,
    table: &crate::RuntimeTable,
    max_bytes: usize,
) -> Result<String, RuntimePortError> {
    validate_export_plan_matches_table(plan, table)?;
    let mut output = String::new();
    append_csv_record(
        &mut output,
        plan.column_names.iter().map(String::as_str),
        max_bytes,
    )?;

    let row_count =
        usize::try_from(table.row_count()).map_err(|_| RuntimePortError::RowCountOutOfRange {
            count: u64::from(table.row_count()),
            max: MAX_RUNTIME_EXPORT_ROW_COUNT,
        })?;
    for row_index in 0..row_count {
        append_csv_record(
            &mut output,
            table.columns().iter().map(|column| {
                column
                    .values()
                    .get(row_index)
                    .map(crate::RuntimeValue::as_display_text)
                    .unwrap_or_default()
            }),
            max_bytes,
        )?;
    }
    Ok(output)
}

fn append_csv_record<I, S>(
    output: &mut String,
    values: I,
    max_bytes: usize,
) -> Result<(), RuntimePortError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    for (column_index, value) in values.into_iter().enumerate() {
        if column_index > 0 {
            append_bounded(output, CSV_DELIMITER, max_bytes)?;
        }
        append_csv_value(output, value.as_ref(), max_bytes)?;
    }
    append_bounded(output, CSV_LINE_FEED, max_bytes)
}

fn append_csv_value(
    output: &mut String,
    value: &str,
    max_bytes: usize,
) -> Result<(), RuntimePortError> {
    let requires_quotes = value.contains(CSV_DELIMITER)
        || value.contains(CSV_QUOTE)
        || value.contains(CSV_LINE_FEED)
        || value.contains(CSV_CARRIAGE_RETURN);
    if requires_quotes {
        append_bounded(output, CSV_QUOTE, max_bytes)?;
    }
    for character in value.chars() {
        append_bounded(output, character, max_bytes)?;
        if requires_quotes && character == CSV_QUOTE {
            append_bounded(output, CSV_QUOTE, max_bytes)?;
        }
    }
    if requires_quotes {
        append_bounded(output, CSV_QUOTE, max_bytes)?;
    }
    Ok(())
}

fn append_bounded(
    output: &mut String,
    character: char,
    max_bytes: usize,
) -> Result<(), RuntimePortError> {
    let next_bytes = output.len().saturating_add(character.len_utf8());
    if next_bytes > max_bytes {
        return Err(RuntimePortError::PayloadTooLarge {
            bytes: next_bytes,
            max: max_bytes,
        });
    }
    output.push(character);
    Ok(())
}

fn validate_row_count(row_count: u64) -> Result<(), RuntimePortError> {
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

fn plan_table_mismatch(
    field: &'static str,
    plan_value: String,
    table_value: String,
) -> RuntimePortError {
    RuntimePortError::PlanTableMismatch {
        field,
        plan_value,
        table_value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW_COUNT: u64 = 2;
    const COLUMN_COUNT: u32 = 1;
    const COLUMN_NAME: &str = "name";
    const SECOND_COLUMN_NAME: &str = "other";
    const COUNT_OVER_BOUND_DELTA: u64 = 1;
    const COLUMN_COUNT_OVER_BOUND_DELTA: usize = 1;
    const TINY_PAYLOAD_LIMIT_BYTES: usize = 4;

    #[test]
    fn runtime_table_export_facts_constructor_uses_backend_neutral_values() {
        let facts = RuntimeTableExportFacts::new(ROW_COUNT, vec![COLUMN_NAME.to_string()]);

        assert_eq!(facts.row_count, ROW_COUNT);
        assert_eq!(facts.column_names, vec![COLUMN_NAME.to_string()]);
    }

    #[test]
    fn plan_table_export_accepts_valid_table_facts() {
        let plan = plan_table_export(RuntimeTableExportFacts::new(
            ROW_COUNT,
            vec![COLUMN_NAME.to_string()],
        ))
        .expect("valid table facts should plan export");

        assert_eq!(plan.row_count, ROW_COUNT);
        assert_eq!(plan.column_count, COLUMN_COUNT);
        assert_eq!(plan.column_names, vec![COLUMN_NAME.to_string()]);
    }

    #[test]
    fn plan_table_export_rejects_missing_columns() {
        let error = plan_table_export(RuntimeTableExportFacts::new(ROW_COUNT, Vec::new()))
            .expect_err("missing columns should fail closed");

        assert_eq!(error, RuntimePortError::MissingColumns);
    }

    #[test]
    fn plan_table_export_rejects_empty_column_name() {
        let error = plan_table_export(RuntimeTableExportFacts::new(
            ROW_COUNT,
            vec!["  ".to_string()],
        ))
        .expect_err("empty column names should fail closed");

        assert_eq!(error, RuntimePortError::EmptyColumnName);
    }

    #[test]
    fn plan_table_export_rejects_duplicate_column_names() {
        let error = plan_table_export(RuntimeTableExportFacts::new(
            ROW_COUNT,
            vec![COLUMN_NAME.to_string(), COLUMN_NAME.to_string()],
        ))
        .expect_err("duplicate column names should fail closed");

        assert_eq!(
            error,
            RuntimePortError::DuplicateColumnName {
                column: COLUMN_NAME.to_string(),
            }
        );
    }

    #[test]
    fn plan_table_export_rejects_row_count_over_public_bound() {
        let error = plan_table_export(RuntimeTableExportFacts::new(
            MAX_RUNTIME_EXPORT_ROW_COUNT + COUNT_OVER_BOUND_DELTA,
            vec![COLUMN_NAME.to_string()],
        ))
        .expect_err("out-of-range row count should fail closed");

        assert_eq!(
            error,
            RuntimePortError::RowCountOutOfRange {
                count: MAX_RUNTIME_EXPORT_ROW_COUNT + COUNT_OVER_BOUND_DELTA,
                max: MAX_RUNTIME_EXPORT_ROW_COUNT,
            }
        );
    }

    #[test]
    fn export_column_count_bound_failure_is_structured() {
        let error =
            validate_column_count(MAX_RUNTIME_EXPORT_COLUMN_COUNT + COLUMN_COUNT_OVER_BOUND_DELTA)
                .expect_err("out-of-range column count should fail closed");

        assert_eq!(
            error,
            RuntimePortError::ColumnCountOutOfRange {
                count: MAX_RUNTIME_EXPORT_COLUMN_COUNT + COLUMN_COUNT_OVER_BOUND_DELTA,
                max: MAX_RUNTIME_EXPORT_COLUMN_COUNT,
            }
        );
    }

    #[test]
    fn render_runtime_table_csv_escapes_delimiters_quotes_and_newlines() {
        let table = crate::RuntimeTable::new(vec![crate::RuntimeColumn::text(
            COLUMN_NAME,
            ["alice,bob", "quote\"value", "line\nvalue"],
        )
        .expect("runtime CSV test column should build")])
        .expect("runtime CSV test table should build");
        let plan = plan_table_export(RuntimeTableExportFacts::from_table(&table))
            .expect("runtime CSV export should plan");

        let output = render_runtime_table_csv(&plan, &table)
            .expect("backend-neutral CSV rendering should succeed");

        assert_eq!(
            output,
            "name\n\"alice,bob\"\n\"quote\"\"value\"\n\"line\nvalue\"\n"
        );
    }

    #[test]
    fn render_runtime_table_csv_rejects_payload_over_bound() {
        let table = runtime_table();
        let plan = plan_table_export(RuntimeTableExportFacts::from_table(&table))
            .expect("runtime CSV export should plan");

        let error = render_runtime_table_csv_with_limit(&plan, &table, TINY_PAYLOAD_LIMIT_BYTES)
            .expect_err("oversized runtime CSV payload should fail closed");

        assert!(matches!(error, RuntimePortError::PayloadTooLarge { .. }));
    }

    #[test]
    fn validate_export_plan_matches_table_accepts_matching_facts() {
        let table = runtime_table();
        let plan = plan_table_export(RuntimeTableExportFacts::from_table(&table))
            .expect("valid table facts should plan export");

        validate_export_plan_matches_table(&plan, &table)
            .expect("matching plan and table should validate");
    }

    #[test]
    fn validate_export_plan_matches_table_rejects_stale_plan_names() {
        let table = runtime_table();
        let plan = RuntimeTableExportPlan {
            row_count: u64::from(table.row_count()),
            column_count: table.column_count(),
            column_names: vec![SECOND_COLUMN_NAME.to_string()],
        };

        let error = validate_export_plan_matches_table(&plan, &table)
            .expect_err("stale plan facts should fail closed");

        assert!(matches!(
            error,
            RuntimePortError::PlanTableMismatch { field, .. }
            if field == COLUMN_NAMES_FIELD
        ));
    }

    fn runtime_table() -> crate::RuntimeTable {
        crate::RuntimeTable::new(vec![crate::RuntimeColumn::text(
            COLUMN_NAME,
            ["alice", "bob"],
        )
        .expect("runtime test column should build")])
        .expect("runtime test table should build")
    }
}
