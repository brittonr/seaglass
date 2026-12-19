use super::*;

const ROW_COUNT: u64 = 2;
const COLUMN_COUNT: u32 = 1;
const COLUMN_NAME: &str = "name";
const SECOND_COLUMN_NAME: &str = "other";
const COUNT_OVER_BOUND_DELTA: u64 = 1;
const COLUMN_COUNT_OVER_BOUND_DELTA: usize = 1;
const UNESCAPED_FORMULA_PAYLOAD_BYTES: usize = 8;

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
    let over_bound = MAX_RUNTIME_EXPORT_ROW_COUNT.saturating_add(COUNT_OVER_BOUND_DELTA);
    let error = plan_table_export(RuntimeTableExportFacts::new(
        over_bound,
        vec![COLUMN_NAME.to_string()],
    ))
    .expect_err("out-of-range row count should fail closed");

    assert_eq!(
        error,
        RuntimePortError::RowCountOutOfRange {
            count: over_bound,
            max: MAX_RUNTIME_EXPORT_ROW_COUNT,
        }
    );
}

#[test]
fn export_column_count_bound_failure_is_structured() {
    let over_bound = MAX_RUNTIME_EXPORT_COLUMN_COUNT.saturating_add(COLUMN_COUNT_OVER_BOUND_DELTA);
    let error = validate_column_count(over_bound)
        .expect_err("out-of-range column count should fail closed");

    assert_eq!(
        error,
        RuntimePortError::ColumnCountOutOfRange {
            count: over_bound,
            max: MAX_RUNTIME_EXPORT_COLUMN_COUNT,
        }
    );
}

#[test]
fn render_runtime_table_csv_hardens_text_and_preserves_typed_negatives() {
    let table = crate::RuntimeTable::new(vec![
        crate::RuntimeColumn::text(
            COLUMN_NAME,
            ["\r=SUM(1,2)", "quote\"value", "line\nvalue", "alice,bob"],
        )
        .expect("text column"),
        crate::RuntimeColumn::integers("amount", [-3, 4, 5, 6]).expect("integer column"),
    ])
    .expect("runtime CSV test table");
    let plan = plan_table_export(RuntimeTableExportFacts::from_table(&table))
        .expect("runtime CSV export should plan");
    let output =
        render_runtime_table_csv(&plan, &table).expect("backend-neutral CSV rendering should pass");
    assert_eq!(
        output.csv_formula_policy,
        Some(seaglass_platform_core::download::payload::CsvFormulaPolicy::Escape)
    );
    let rows = csv::Reader::from_reader(output.content.as_bytes())
        .records()
        .collect::<Result<Vec<_>, _>>()
        .expect("CSV text should decode");
    assert_eq!(rows[0].get(0), Some("'\r=SUM(1,2)"));
    assert_eq!(rows[0].get(1), Some("-3"));
    assert_eq!(rows[1].get(0), Some("quote\"value"));
    assert_eq!(rows[2].get(0), Some("line\nvalue"));
    assert_eq!(rows[3].get(0), Some("alice,bob"));
}

#[test]
fn render_runtime_table_csv_escapes_headers_without_mutating_table_or_plan() {
    let table = crate::RuntimeTable::new(vec![
        crate::RuntimeColumn::text(" =cmd", ["safe"]).expect("text column"),
        crate::RuntimeColumn::integers("-amount", [-3]).expect("integer column"),
        crate::RuntimeColumn::text("plain", ["ok"]).expect("plain column"),
    ])
    .expect("runtime table");
    let plan = plan_table_export(RuntimeTableExportFacts::from_table(&table)).expect("plan");
    let export = render_runtime_table_csv(&plan, &table).expect("CSV export");
    let mut reader = csv::Reader::from_reader(export.content.as_bytes());
    assert_eq!(
        reader.headers().expect("decoded headers"),
        &csv::StringRecord::from(vec!["' =cmd", "'-amount", "plain"])
    );
    assert_eq!(
        reader
            .records()
            .next()
            .expect("row")
            .expect("decoded row")
            .get(1),
        Some("-3")
    );
    assert_eq!(plan.column_names, vec![" =cmd", "-amount", "plain"]);
    assert_eq!(table.column_names(), plan.column_names);
}

#[test]
fn render_runtime_csv_rejects_colliding_escaped_headers() {
    let table = crate::RuntimeTable::new(vec![
        crate::RuntimeColumn::text("=secret", ["ok"]).expect("text"),
        crate::RuntimeColumn::text("'=secret", ["ok"]).expect("text"),
    ])
    .expect("table");
    let plan = plan_table_export(RuntimeTableExportFacts::from_table(&table)).expect("plan");
    let error = render_runtime_table_csv(&plan, &table).expect_err("collision");
    assert_eq!(error, RuntimePortError::EscapedHeaderCollision { index: 1 });
    assert!(!error.to_string().contains("secret"));
}

#[test]
fn render_runtime_table_csv_rejects_payload_over_bound() {
    let table = crate::RuntimeTable::new(vec![
        crate::RuntimeColumn::text(COLUMN_NAME, ["=1"]).expect("formula text")
    ])
    .expect("runtime table");
    let plan = plan_table_export(RuntimeTableExportFacts::from_table(&table))
        .expect("runtime CSV export should plan");
    let error = super::format::render_runtime_table_csv_with_limit(
        &plan,
        &table,
        UNESCAPED_FORMULA_PAYLOAD_BYTES,
    )
    .expect_err("escaped formula must count against payload bound");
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
