pub(super) const DEFAULT_SHEET_NAME: &str = "Sheet1";
pub(super) const HEADER_ROW_COUNT: usize = 1;
pub(super) const MIN_HEADER_CELL_COUNT: usize = 2;
pub(super) const EMPTY_INTEGER_CELL_VALUE: i64 = 0;
pub(super) const BYTES_PER_MEBIBYTE: u64 = 1_048_576;

/// Default Excel workbook byte budget: 1 GiB.
pub const DEFAULT_EXCEL_WORKBOOK_MAX_MIB: u64 = 1_000;
/// Default maximum worksheet count accepted by the importer.
pub const DEFAULT_EXCEL_MAX_SHEETS: usize = 64;
/// Default maximum row count accepted per worksheet.
pub const DEFAULT_EXCEL_MAX_ROWS: usize = 1_000_000;
/// Default maximum column count accepted per worksheet.
pub const DEFAULT_EXCEL_MAX_COLUMNS: usize = 16_384;
/// Default maximum worksheet cell count accepted before materialization.
pub const DEFAULT_EXCEL_MAX_CELLS: usize = 10_000_000;
/// Default maximum UTF-8 bytes accepted for an individual cell value.
pub const DEFAULT_EXCEL_MAX_CELL_BYTES: usize = 1_048_576;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExcelImportLimits {
    pub max_workbook_mib: u64,
    pub max_sheets: usize,
    pub max_rows: usize,
    pub max_columns: usize,
    pub max_cells: usize,
    pub max_cell_bytes: usize,
}

impl Default for ExcelImportLimits {
    fn default() -> Self {
        Self {
            max_workbook_mib: DEFAULT_EXCEL_WORKBOOK_MAX_MIB,
            max_sheets: DEFAULT_EXCEL_MAX_SHEETS,
            max_rows: DEFAULT_EXCEL_MAX_ROWS,
            max_columns: DEFAULT_EXCEL_MAX_COLUMNS,
            max_cells: DEFAULT_EXCEL_MAX_CELLS,
            max_cell_bytes: DEFAULT_EXCEL_MAX_CELL_BYTES,
        }
    }
}

/// A simple enum to represent a column's inferred type:
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InferredType {
    Int,
    Float,
    String,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ExcelWorksheetRequest<'a> {
    pub(super) path: &'a str,
    pub(super) sheet_name: &'a str,
    pub(super) limits: ExcelImportLimits,
}
