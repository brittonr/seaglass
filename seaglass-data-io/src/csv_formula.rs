//! CSV spreadsheet-formula policy (RT-3).
//!
//! Cells whose first meaningful character is a formula leader (`=`, `+`, `-`,
//! `@`) are interpreted as formulas when the exported CSV opens in a
//! spreadsheet client. `Escape` neutralizes such string cells with a leading
//! apostrophe. `Reject` returns a typed diagnostic naming the column. Numeric
//! columns and benign strings are never touched.

use polars::prelude::{ChunkApply, Column, DataFrame, IntoColumn, PolarsResult};
use std::borrow::Cow;

/// Formula leaders recognized after leading ASCII whitespace/control chars.
pub const FORMULA_LEADERS: [u8; 4] = [b'=', b'+', b'-', b'@'];

/// Explicit CSV formula policy.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CsvFormulaPolicy {
    /// Prefix formula-leading string cells with an apostrophe (default).
    #[default]
    Escape,
    /// Reject the export if any formula-leading string cell exists.
    Reject,
    /// Serialize cells unchanged.
    Preserve,
}

fn is_formula_leading(cell: &str) -> bool {
    let bytes = cell.as_bytes();
    let mut index = 0;
    while index < bytes.len()
        && (bytes[index].is_ascii_whitespace() || bytes[index].is_ascii_control())
    {
        index += 1;
    }
    if index >= bytes.len() {
        return false;
    }
    FORMULA_LEADERS.contains(&bytes[index])
}

/// Apply the formula policy to one string column. Returns the amended column.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "each destructive CSV policy variant requires explicit semantics and compiler-enforced review"
    )
)]
fn apply_to_string_column(column: &Column, policy: CsvFormulaPolicy) -> Result<Column, String> {
    debug_assert!(matches!(column.dtype(), polars::prelude::DataType::String));
    let chunked = column
        .str()
        .map_err(|error| format!("column '{}' is not string-typed: {error}", column.name()))?;
    debug_assert_eq!(chunked.len(), column.len());
    match policy {
        CsvFormulaPolicy::Escape => {
            let escaped = chunked.apply(|value: Option<&str>| {
                value.map(|text| {
                    let amended = if is_formula_leading(text) {
                        format!("'{text}")
                    } else {
                        text.to_string()
                    };
                    Cow::Owned::<'_, str>(amended)
                })
            });
            Ok(escaped.into_column())
        }
        CsvFormulaPolicy::Reject => {
            for (row, value) in chunked.iter().enumerate() {
                if let Some(text) = value {
                    if is_formula_leading(text) {
                        return Err(format!(
                            "CSV formula-leader cell at row {row} in column '{}'",
                            column.name()
                        ));
                    }
                }
            }
            Ok(column.clone())
        }
        CsvFormulaPolicy::Preserve => Ok(column.clone()),
    }
}

/// Apply the reviewed formula policy across all string columns.
pub fn apply_csv_formula_policy(
    dataframe: &DataFrame,
    policy: CsvFormulaPolicy,
) -> PolarsResult<DataFrame> {
    let mut output = dataframe.clone();
    for column in dataframe
        .columns()
        .iter()
        .filter(|column| matches!(column.dtype(), polars::prelude::DataType::String))
    {
        let amended = apply_to_string_column(column, policy)
            .map_err(|message| polars::prelude::PolarsError::ComputeError(message.into()))?;
        output.with_column(amended)?;
    }
    Ok(output)
}

/// Pure predicate: does this cell begin with a formula leader? Public for tests.
pub fn cell_is_formula_leading(cell: &str) -> bool {
    is_formula_leading(cell)
}

#[cfg(test)]
mod redteam_tests {
    use super::*;
    use polars::prelude::df;

    fn string_values(dataframe: &DataFrame, column: &str) -> Vec<Option<String>> {
        dataframe
            .column(column)
            .expect("column")
            .str()
            .expect("string")
            .iter()
            .map(|value| value.map(str::to_owned))
            .collect()
    }

    #[test]
    fn escape_neutralizes_formula_leaders_only() {
        let data = df!(
            "name" => ["=HYPERLINK(\"http://x\")", "+SUM(A:A)", "-1+2", "@SUM(B:B)", "alice", "  -lead with space", "plain"],
            "age" => [1i64, 2, 3, 4, 5, 6, 7],
        )
        .expect("fixture");

        let escaped =
            apply_csv_formula_policy(&data, CsvFormulaPolicy::Escape).expect("escape is total");
        assert_eq!(
            string_values(&escaped, "name"),
            vec![
                Some("'=HYPERLINK(\"http://x\")".to_string()),
                Some("'+SUM(A:A)".to_string()),
                Some("'-1+2".to_string()),
                Some("'@SUM(B:B)".to_string()),
                Some("alice".to_string()),
                Some("'  -lead with space".to_string()),
                Some("plain".to_string()),
            ]
        );
        // Numeric column untouched.
        assert_eq!(
            escaped
                .column("age")
                .expect("age")
                .i64()
                .expect("i64")
                .get(0),
            Some(1)
        );
    }

    #[test]
    fn preserve_keeps_bytes() {
        let data = df!("name" => ["=A", "ok"]).expect("fixture");
        let kept = apply_csv_formula_policy(&data, CsvFormulaPolicy::Preserve).expect("preserve");
        assert_eq!(
            string_values(&kept, "name"),
            vec![Some("=A".to_string()), Some("ok".to_string())]
        );
    }

    #[test]
    fn reject_names_offending_column() {
        let data = df!("name" => ["=A", "ok"]).expect("fixture");
        let error = apply_csv_formula_policy(&data, CsvFormulaPolicy::Reject)
            .expect_err("reject must fail on formula leaders");
        assert!(error.to_string().contains("name"));
    }

    #[test]
    fn null_and_empty_cells_are_untouched() {
        let data = df!("name" => [Some(""), None, Some("=x")]).expect("fixture");
        let escaped = apply_csv_formula_policy(&data, CsvFormulaPolicy::Escape).expect("escape");
        assert_eq!(
            string_values(&escaped, "name"),
            vec![Some(String::new()), None, Some("'=x".to_string())]
        );
    }

    #[test]
    fn leading_whitespace_before_leader_is_escaped() {
        let data = df!("name" => ["\t=SUM(1,2)", " =up", "  plain"]).expect("fixture");
        let escaped = apply_csv_formula_policy(&data, CsvFormulaPolicy::Escape).expect("escape");
        assert_eq!(
            string_values(&escaped, "name"),
            vec![
                Some("'\t=SUM(1,2)".to_string()),
                Some("' =up".to_string()),
                Some("  plain".to_string()),
            ]
        );
    }
}
