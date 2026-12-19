//! CSV spreadsheet-formula policy (RT-3).
//!
//! Text headers and string cells whose first meaningful character is a formula
//! leader (`=`, `+`, `-`, `@`) can be interpreted as formulas by spreadsheets.
//! `Escape` prefixes an apostrophe in CSV output; `Reject` fails before
//! serialization. The original DataFrame and typed numeric cells are unchanged.

use polars::prelude::{ChunkApply, Column, DataFrame, IntoColumn, PolarsResult};
use seaglass_platform_core::download::payload::{self, CsvFormulaPolicy};
use std::borrow::Cow;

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
            if !chunked
                .iter()
                .any(|value| value.is_some_and(payload::csv_formula_leading))
            {
                return Ok(column.clone());
            }
            let escaped = chunked.apply(|value| {
                value.map(|text| {
                    if payload::csv_formula_leading(text) {
                        Cow::Owned(format!("'{text}"))
                    } else {
                        Cow::Borrowed(text)
                    }
                })
            });
            Ok(escaped.into_column())
        }
        CsvFormulaPolicy::Reject => {
            for (row, value) in chunked.iter().enumerate() {
                if value.is_some_and(payload::csv_formula_leading) {
                    return Err(format!(
                        "CSV formula-leader cell at row {row} in column '{}'",
                        column.name()
                    ));
                }
            }
            Ok(column.clone())
        }
        CsvFormulaPolicy::Preserve => Ok(column.clone()),
    }
}

/// Check all serialized headers before changing any column or cell.
fn validate_csv_headers(dataframe: &DataFrame, policy: CsvFormulaPolicy) -> PolarsResult<()> {
    debug_assert_ne!(policy, CsvFormulaPolicy::Preserve);
    let Some(index) = dataframe
        .columns()
        .iter()
        .position(|column| payload::csv_formula_leading(column.name().as_str()))
    else {
        return Ok(());
    };
    if policy == CsvFormulaPolicy::Reject {
        return Err(polars::prelude::PolarsError::ComputeError(
            format!("CSV formula-leader header at column index {index}").into(),
        ));
    }
    if policy == CsvFormulaPolicy::Escape {
        if let Some((index, earlier_name, name)) = payload::csv_escaped_header_collision_names(
            dataframe
                .columns()
                .iter()
                .map(|column| column.name().as_str()),
        ) {
            return Err(polars::prelude::PolarsError::ComputeError(
                format!(
                    "CSV escaped header collision at column index {index}: '{earlier_name}' and '{name}' become the same header"
                )
                .into(),
            ));
        }
    }
    Ok(())
}

/// Apply the reviewed formula policy to headers and string columns without
/// changing the source frame.
pub fn apply_csv_formula_policy(
    dataframe: &DataFrame,
    policy: CsvFormulaPolicy,
) -> PolarsResult<DataFrame> {
    apply_csv_formula_policy_with_header(dataframe, policy, true)
}

/// Apply the same cell policy when the CSV writer omits its header record.
pub fn apply_csv_formula_policy_with_header(
    dataframe: &DataFrame,
    policy: CsvFormulaPolicy,
    include_header: bool,
) -> PolarsResult<DataFrame> {
    if policy == CsvFormulaPolicy::Preserve {
        return Ok(dataframe.clone());
    }
    if include_header {
        validate_csv_headers(dataframe, policy)?;
    }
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
    if include_header && policy == CsvFormulaPolicy::Escape {
        for column in dataframe
            .columns()
            .iter()
            .filter(|column| payload::csv_formula_leading(column.name().as_str()))
        {
            let original = column.name().as_str();
            let escaped = payload::escape_csv_formula_field(original).into_owned();
            output.rename(original, escaped.into())?;
        }
    }
    debug_assert_eq!(output.shape(), dataframe.shape());
    debug_assert!(
        output
            .columns()
            .iter()
            .zip(dataframe.columns())
            .all(|(amended, original)| amended.dtype() == original.dtype())
    );
    Ok(output)
}

/// Pure predicate: does this cell begin with a formula leader? Public for tests.
pub fn cell_is_formula_leading(cell: &str) -> bool {
    payload::csv_formula_leading(cell)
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
    #[test]
    fn header_policy_preserves_source_and_rejects_ambiguous_or_hostile_headers() {
        let data = df!(
            "=danger" => ["ok"],
            " +plus" => ["ok"],
            "\t-minus" => ["ok"],
            "\r@at" => ["ok"],
            "normal" => ["ok"],
        )
        .expect("source");
        let escaped = apply_csv_formula_policy(&data, CsvFormulaPolicy::Escape).expect("escape");
        assert_eq!(
            escaped
                .get_column_names()
                .iter()
                .map(|name| name.as_str())
                .collect::<Vec<_>>(),
            vec!["'=danger", "' +plus", "'\t-minus", "'\r@at", "normal"]
        );
        assert_eq!(
            data.get_column_names()
                .iter()
                .map(|name| name.as_str())
                .collect::<Vec<_>>(),
            vec!["=danger", " +plus", "\t-minus", "\r@at", "normal"]
        );
        let escaped_again = apply_csv_formula_policy(&escaped, CsvFormulaPolicy::Escape)
            .expect("idempotent escape");
        assert_eq!(escaped_again.get_column_names(), escaped.get_column_names());
        let preserved =
            apply_csv_formula_policy(&data, CsvFormulaPolicy::Preserve).expect("preserve");
        assert_eq!(preserved.get_column_names(), data.get_column_names());
        let rejected = apply_csv_formula_policy(&data, CsvFormulaPolicy::Reject)
            .expect_err("hostile header must reject")
            .to_string();
        assert!(rejected.contains("column index 0"), "{rejected}");
        assert!(!rejected.contains("danger"), "{rejected}");

        let collision = df!("=danger" => [1], "'=danger" => [2]).expect("source");
        let error = apply_csv_formula_policy(&collision, CsvFormulaPolicy::Escape)
            .expect_err("escaped header would collide");
        assert!(error.to_string().contains("collision"), "{error}");
        assert_eq!(collision.width(), 2);
    }
}
