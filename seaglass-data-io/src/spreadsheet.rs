//! Excel workbook reading and conversion.

mod archive;
mod cfb;
mod limits;
mod memory;
mod model;
mod path;
mod table;
#[cfg(test)]
mod tests;

pub use memory::{
    read_excel_from_buffer, read_excel_from_buffer_with_limits, read_excel_from_buffer_with_report,
};
pub use model::{
    ExcelColumnErrorCells, ExcelImportLimits, ExcelImportReport, DEFAULT_EXCEL_MAX_CELLS,
    DEFAULT_EXCEL_MAX_CELL_BYTES, DEFAULT_EXCEL_MAX_COLUMNS, DEFAULT_EXCEL_MAX_ROWS,
    DEFAULT_EXCEL_MAX_SHEETS, DEFAULT_EXCEL_WORKBOOK_MAX_MIB, XLS_COMPOUND_FILE_SIGNATURE,
};
pub use path::{
    read_excel_to_dataframe, read_excel_to_dataframe_with_limits,
    read_excel_to_dataframe_with_report,
};
