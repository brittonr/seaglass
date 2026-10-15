pub(super) mod csv;

const EDGE_FIRST_INDEX: usize = 0;
const EDGE_SECOND_INDEX: usize = 1;
const EVENT_DATE: &str = "event_date";
const FIELD_AMOUNT: &str = "amount";
const FIELD_STATUS: &str = "status";
const INVALID_DATE_VALUE: &str = "not-a-date";
const INVALID_STATUS_PREFIX: &str = "invalid_status_";
const VALID_AMOUNT_MAX: i64 = 12;
const VALID_AMOUNT_MIN: i64 = 10;
const VALID_DATE_MAX: &str = "2024-01-03";
const VALID_DATE_MIN: &str = "2024-01-01";
const VALID_ROW_TOTAL: usize = 8;
const VALID_STATUS_NEW: &str = "new";
const VALID_STATUS_PAID: &str = "paid";

struct FieldExpectation<'a> {
    row_index: usize,
    name: &'a str,
    expected: &'a str,
}

struct FieldValue<'a> {
    name: &'a str,
    expected: &'a str,
}

struct JsonExpectation {
    key: &'static str,
    expected: serde_json::Value,
}

pub(super) fn validate_outputs(out_dir: &std::path::Path) -> super::Result<()> {
    validate_summary(out_dir)?;
    let valid_rows = read_csv(&out_dir.join(super::VALID_A_CSV_NAME))?;
    validate_valid_rows(&valid_rows)?;
    let edge_rows = read_csv(&out_dir.join(super::EDGE_CSV_NAME))?;
    validate_edge_rows(&edge_rows)?;
    let invalid_rows = read_csv(&out_dir.join(super::INVALID_CSV_NAME))?;
    validate_invalid_rows(&invalid_rows)
}

fn validate_valid_rows(rows: &[csv::Row]) -> super::Result<()> {
    debug_assert!(VALID_AMOUNT_MIN <= VALID_AMOUNT_MAX);
    debug_assert!(VALID_DATE_MIN <= VALID_DATE_MAX);

    if rows.len() != VALID_ROW_TOTAL {
        return Err(error(format!(
            "expected {VALID_ROW_TOTAL} valid rows, got {}",
            rows.len()
        )));
    }
    for row in rows {
        validate_valid_row(row)?;
    }
    Ok(())
}

fn validate_valid_row(row: &[(String, String)]) -> super::Result<()> {
    debug_assert!(!row.is_empty());
    debug_assert!(VALID_AMOUNT_MIN <= VALID_AMOUNT_MAX);

    let amount = parse_i64(csv::field(row, FIELD_AMOUNT)?)?;
    if !(VALID_AMOUNT_MIN..=VALID_AMOUNT_MAX).contains(&amount) {
        return Err(error(format!("valid amount out of range: {amount}")));
    }
    let status = csv::field(row, FIELD_STATUS)?;
    if status != VALID_STATUS_NEW && status != VALID_STATUS_PAID {
        return Err(error(format!("unexpected valid status: {status}")));
    }
    let event_date = csv::field(row, EVENT_DATE)?;
    if !(VALID_DATE_MIN..=VALID_DATE_MAX).contains(&event_date) {
        return Err(error(format!(
            "valid event_date out of range: {event_date}"
        )));
    }
    Ok(())
}

fn validate_edge_rows(rows: &[csv::Row]) -> super::Result<()> {
    debug_assert!(rows.len() > EDGE_SECOND_INDEX);
    debug_assert!(EDGE_FIRST_INDEX < EDGE_SECOND_INDEX);

    assert_field(
        rows,
        FieldExpectation {
            row_index: EDGE_FIRST_INDEX,
            name: FIELD_AMOUNT,
            expected: "10",
        },
    )?;
    assert_field(
        rows,
        FieldExpectation {
            row_index: EDGE_SECOND_INDEX,
            name: FIELD_AMOUNT,
            expected: "12",
        },
    )?;
    assert_field(
        rows,
        FieldExpectation {
            row_index: EDGE_FIRST_INDEX,
            name: EVENT_DATE,
            expected: VALID_DATE_MIN,
        },
    )?;
    assert_field(
        rows,
        FieldExpectation {
            row_index: EDGE_SECOND_INDEX,
            name: EVENT_DATE,
            expected: VALID_DATE_MAX,
        },
    )
}

fn validate_invalid_rows(rows: &[csv::Row]) -> super::Result<()> {
    debug_assert!(VALID_AMOUNT_MIN <= VALID_AMOUNT_MAX);
    debug_assert!(!INVALID_STATUS_PREFIX.is_empty());

    if !rows.iter().any(contains_invalid_amount) {
        return Err(error("expected at least one invalid amount"));
    }
    for row in rows {
        if !csv::field(row, FIELD_STATUS)?.starts_with(INVALID_STATUS_PREFIX) {
            return Err(error("expected invalid status prefix"));
        }
        assert_eq_field(
            row,
            FieldValue {
                name: EVENT_DATE,
                expected: INVALID_DATE_VALUE,
            },
        )?;
    }
    Ok(())
}

fn contains_invalid_amount(row: &csv::Row) -> bool {
    csv::field(row, FIELD_AMOUNT)
        .ok()
        .and_then(|value| value.parse::<i64>().ok())
        .is_some_and(|amount| !(VALID_AMOUNT_MIN..=VALID_AMOUNT_MAX).contains(&amount))
}

fn validate_summary(out_dir: &std::path::Path) -> super::Result<()> {
    debug_assert!(super::VALID_ROW_TOTAL > 0);
    debug_assert!(!super::MODE_VALID.is_empty());

    let path = out_dir.join(super::VALID_SUMMARY_A_NAME);
    let summary = super::files::read_json(&path)?;
    let expected_input = out_dir.join(super::SCHEMA_FILE_NAME).display().to_string();
    assert_json_eq(
        &summary,
        JsonExpectation {
            key: "dataset",
            expected: serde_json::json!("orders"),
        },
    )?;
    assert_json_eq(
        &summary,
        JsonExpectation {
            key: "rows",
            expected: serde_json::json!(VALID_ROW_TOTAL),
        },
    )?;
    assert_json_eq(
        &summary,
        JsonExpectation {
            key: "seed",
            expected: serde_json::json!(super::SEED_DETERMINISTIC),
        },
    )?;
    assert_json_eq(
        &summary,
        JsonExpectation {
            key: "mode",
            expected: serde_json::json!(super::MODE_VALID),
        },
    )?;
    assert_json_eq(
        &summary,
        JsonExpectation {
            key: "input",
            expected: serde_json::json!(expected_input),
        },
    )?;
    assert_json_eq(
        &summary,
        JsonExpectation {
            key: "output_format",
            expected: serde_json::json!("csv"),
        },
    )?;
    assert_json_eq(
        &summary,
        JsonExpectation {
            key: "columns",
            expected: serde_json::json!([FIELD_AMOUNT, FIELD_STATUS, EVENT_DATE]),
        },
    )?;
    assert_json_eq(
        &summary,
        JsonExpectation {
            key: "warnings",
            expected: serde_json::json!([]),
        },
    )
}

fn read_csv(path: &std::path::Path) -> super::Result<Vec<csv::Row>> {
    let content = super::files::read_file(path)?;
    csv::parse(&content)
}

fn assert_field(rows: &[csv::Row], expectation: FieldExpectation<'_>) -> super::Result<()> {
    let row = rows
        .get(expectation.row_index)
        .ok_or_else(|| error(format!("missing row {}", expectation.row_index)))?;
    assert_eq_field(
        row,
        FieldValue {
            name: expectation.name,
            expected: expectation.expected,
        },
    )
}

fn assert_eq_field(row: &[(String, String)], expectation: FieldValue<'_>) -> super::Result<()> {
    let actual = csv::field(row, expectation.name)?;
    if actual == expectation.expected {
        Ok(())
    } else {
        Err(error(format!(
            "expected {}={}, got {actual}",
            expectation.name, expectation.expected
        )))
    }
}

fn parse_i64(value: &str) -> super::Result<i64> {
    value
        .parse()
        .map_err(|source| error(format!("could not parse integer {value}: {source}")))
}

fn assert_json_eq(summary: &serde_json::Value, expectation: JsonExpectation) -> super::Result<()> {
    let actual = summary
        .get(expectation.key)
        .ok_or_else(|| error(format!("summary missing {}", expectation.key)))?;
    if *actual == expectation.expected {
        Ok(())
    } else {
        Err(error(format!(
            "summary {} mismatch: expected {}, got {actual}",
            expectation.key, expectation.expected
        )))
    }
}

fn error(message: impl Into<String>) -> super::Error {
    super::Error::Validation(message.into())
}
