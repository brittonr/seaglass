//! Excel workbook reading and conversion.

mod limits;
mod memory;
mod model;
mod path;
mod table;
#[cfg(test)]
mod tests;

pub use memory::{read_excel_from_buffer, read_excel_from_buffer_with_limits};
pub use model::{
    ExcelImportLimits, DEFAULT_EXCEL_MAX_CELLS, DEFAULT_EXCEL_MAX_CELL_BYTES,
    DEFAULT_EXCEL_MAX_COLUMNS, DEFAULT_EXCEL_MAX_ROWS, DEFAULT_EXCEL_MAX_SHEETS,
    DEFAULT_EXCEL_WORKBOOK_MAX_MIB,
};
pub use path::{read_excel_to_dataframe, read_excel_to_dataframe_with_limits};
