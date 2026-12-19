pub(super) const HEADER_ROW_COUNT: usize = 1;
pub(super) const PREFERRED_HEADER_CELL_COUNT: usize = 2;
pub(super) const BYTES_PER_MEBIBYTE: u64 = 1_048_576;

/// Default Excel workbook byte budget: 64 MiB.
pub const DEFAULT_EXCEL_WORKBOOK_MAX_MIB: u64 = 64;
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

/// Legacy OLE/BIFF inputs are capped before constructing calamine readers.
pub(super) const MAX_LEGACY_XLS_WORKBOOK_MIB: u64 = 64;
pub const XLS_COMPOUND_FILE_SIGNATURE: [u8; 8] = [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];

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

/// A column's inferred type; blank and error cells are nulls in every type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InferredType {
    /// Every nonblank cell is an integral number inside `[-2^63, 2^63)`.
    Int,
    /// Every nonblank cell is a number, at least one outside the `Int` rule.
    Float,
    /// Every nonblank cell is a boolean.
    Boolean,
    /// Every nonempty cell is a typed Excel date at midnight.
    Date,
    /// Every nonempty cell is a typed Excel date, at least one with a time of day.
    DateTime,
    /// Every nonempty cell is a typed Excel time of day.
    Time,
    /// Every nonblank cell is an elapsed time (`[h]:mm:ss` format or ISO 8601 duration).
    Duration,
    /// All-blank columns and columns mixing kinds of value.
    String,
}

/// Error cells (`#DIV/0!`, `#N/A`, ...) in one imported column, all loaded as nulls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcelColumnErrorCells {
    /// The column's header text.
    pub column: String,
    /// How many of its data cells held an Excel error value.
    pub count: usize,
}

/// Cell-level diagnostics from one worksheet import.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExcelImportReport {
    /// Columns with error cells, in column order; columns without errors are omitted.
    pub error_cells: Vec<ExcelColumnErrorCells>,
}

impl ExcelImportReport {
    /// Error cells across every column.
    pub fn total_error_cells(&self) -> usize {
        self.error_cells.iter().map(|column| column.count).sum()
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ExcelWorksheetRequest<'a> {
    pub(super) path: &'a str,
    pub(super) sheet_name: Option<&'a str>,
    pub(super) limits: ExcelImportLimits,
}
