use super::*;

const EXCEL_FIXTURE: &[u8] = include_bytes!("../../tests/fixtures/simple.xlsx");

fn limits_with_small_budget() -> ExcelImportLimits {
    ExcelImportLimits {
        max_workbook_mib: DEFAULT_EXCEL_WORKBOOK_MAX_MIB,
        max_sheets: DEFAULT_EXCEL_MAX_SHEETS,
        max_rows: DEFAULT_EXCEL_MAX_ROWS,
        max_columns: DEFAULT_EXCEL_MAX_COLUMNS,
        max_cells: DEFAULT_EXCEL_MAX_CELLS,
        max_cell_bytes: DEFAULT_EXCEL_MAX_CELL_BYTES,
    }
}

#[test]
fn buffer_import_allows_default_limits() {
    let dataframe = read_excel_from_buffer_with_limits(EXCEL_FIXTURE, ExcelImportLimits::default())
        .expect("fixture should import within default limits");

    assert_eq!(dataframe.height(), 1);
    assert_eq!(dataframe.width(), 2);
}

#[test]
fn buffer_import_rejects_workbook_byte_budget_before_parse() {
    let mut excel_budget = limits_with_small_budget();
    excel_budget.max_workbook_mib = 0;

    let error = read_excel_from_buffer_with_limits(EXCEL_FIXTURE, excel_budget)
        .expect_err("oversized workbook should be rejected");

    assert!(error.to_string().contains("workbook byte budget exceeded"));
}

#[test]
fn buffer_import_rejects_row_budget_before_dataframe_build() {
    let mut excel_budget = limits_with_small_budget();
    excel_budget.max_rows = 1;

    let error = read_excel_from_buffer_with_limits(EXCEL_FIXTURE, excel_budget)
        .expect_err("row budget should be rejected before dataframe build");

    assert!(error.to_string().contains("row budget exceeded"));
}

#[test]
fn path_import_rejects_workbook_byte_budget_before_open() {
    let directory = tempfile::tempdir().expect("tempdir should be created");
    let input = directory.path().join("simple.xlsx");
    std::fs::write(&input, EXCEL_FIXTURE).expect("fixture should write");
    let mut excel_budget = limits_with_small_budget();
    excel_budget.max_workbook_mib = 0;

    let error = read_excel_to_dataframe_with_limits(
        input.to_str().expect("path should be utf-8"),
        None,
        excel_budget,
    )
    .expect_err("oversized workbook should be rejected");

    assert!(error.to_string().contains("workbook byte budget exceeded"));
}
