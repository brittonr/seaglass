const INVALID_ELEMENT_NAME: &str = "unsupported generated XML element name";
const NO_COLUMNS: &str = "generated XML dataset has no columns";
const DUPLICATE_COLUMNS: &str = "generated XML dataset has duplicate columns";
const DUPLICATE_ROW_CELL: &str = "generated XML row has duplicate columns";
const UNKNOWN_ROW_CELL: &str = "generated XML row references an unknown column";
const SIMPLE_COLUMN_NAMES: &str = "generated XML column names must be simple element names";

#[derive(Debug, thiserror::Error)]
pub enum GeneratedXmlError {
    #[error("only Seaglass-generated XML datasets are supported as XML sources: {0}")]
    UnsupportedShape(String),

    #[error("Failed to parse generated XML: {0}")]
    Parse(String),

    #[error("Failed to build XML DataFrame: {0}")]
    DataFrame(String),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GeneratedXmlTable {
    pub(super) columns: Vec<String>,
    pub(super) rows: Vec<GeneratedXmlRow>,
}

impl GeneratedXmlTable {
    pub fn new(
        columns: Vec<String>,
        rows: Vec<GeneratedXmlRow>,
    ) -> Result<Self, GeneratedXmlError> {
        let table = Self { columns, rows };
        validate_table(&table)?;
        Ok(table)
    }

    pub fn columns(&self) -> &[String] {
        &self.columns
    }

    pub fn rows(&self) -> &[GeneratedXmlRow] {
        &self.rows
    }

    pub(super) fn remember_column(&mut self, column_name: &str) {
        debug_assert!(!column_name.is_empty(), "column name should not be empty");
        debug_assert!(
            column_name.is_char_boundary(column_name.len()),
            "column name should be valid UTF-8"
        );
        if !self.columns.iter().any(|known| known == column_name) {
            self.columns.push(column_name.to_string());
        }
    }

    pub(super) fn push_row(&mut self, row: GeneratedXmlRow) {
        self.rows.push(row);
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GeneratedXmlRow {
    pub(super) cells: Vec<GeneratedXmlCell>,
}

impl GeneratedXmlRow {
    pub fn new(cells: Vec<GeneratedXmlCell>) -> Self {
        Self { cells }
    }

    pub fn cells(&self) -> &[GeneratedXmlCell] {
        &self.cells
    }

    pub(super) fn has_cell(&self, column_name: &str) -> bool {
        self.cells.iter().any(|cell| cell.column == column_name)
    }

    pub(super) fn push_cell(&mut self, cell: GeneratedXmlCell) {
        self.cells.push(cell);
    }

    pub(super) fn value_for(&self, column_name: &str) -> Option<&Option<String>> {
        self.cells
            .iter()
            .find(|cell| cell.column == column_name)
            .map(|cell| &cell.value)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GeneratedXmlCell {
    pub(super) column: String,
    pub(super) value: Option<String>,
}

impl GeneratedXmlCell {
    pub fn new(column: impl Into<String>, value: Option<String>) -> Self {
        Self {
            column: column.into(),
            value,
        }
    }

    pub fn column(&self) -> &str {
        &self.column
    }

    pub fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }
}

pub(super) fn element_name(bytes: &[u8]) -> Result<String, GeneratedXmlError> {
    debug_assert!(!bytes.is_empty(), "element name bytes should not be empty");
    let name =
        std::str::from_utf8(bytes).map_err(|error| GeneratedXmlError::Parse(error.to_string()))?;
    debug_assert_eq!(name.as_bytes(), bytes);
    if !is_supported_element_name(name) {
        return Err(invalid_shape(INVALID_ELEMENT_NAME));
    }
    Ok(name.to_string())
}

pub(super) fn validate_table(table: &GeneratedXmlTable) -> Result<(), GeneratedXmlError> {
    if table.columns.is_empty() {
        return Err(invalid_shape(NO_COLUMNS));
    }

    let mut known_columns = std::collections::BTreeSet::new();
    for column_name in &table.columns {
        validate_column_name(column_name)?;
        if !known_columns.insert(column_name.as_str()) {
            return Err(invalid_shape(DUPLICATE_COLUMNS));
        }
    }

    for row in &table.rows {
        validate_row(row, &known_columns)?;
    }

    Ok(())
}

pub(super) fn validate_column_name(column_name: &str) -> Result<(), GeneratedXmlError> {
    if !is_supported_element_name(column_name) {
        return Err(invalid_shape(SIMPLE_COLUMN_NAMES));
    }
    Ok(())
}

pub(super) fn invalid_shape(reason: &str) -> GeneratedXmlError {
    debug_assert!(!reason.is_empty(), "invalid-shape reason should be present");
    debug_assert!(
        reason.is_char_boundary(reason.len()),
        "invalid-shape reason should be valid UTF-8"
    );
    GeneratedXmlError::UnsupportedShape(reason.to_string())
}

fn validate_row(
    row: &GeneratedXmlRow,
    known_columns: &std::collections::BTreeSet<&str>,
) -> Result<(), GeneratedXmlError> {
    let mut row_columns = std::collections::BTreeSet::new();
    for cell in &row.cells {
        if !known_columns.contains(cell.column.as_str()) {
            return Err(invalid_shape(UNKNOWN_ROW_CELL));
        }
        if !row_columns.insert(cell.column.as_str()) {
            return Err(invalid_shape(DUPLICATE_ROW_CELL));
        }
    }
    Ok(())
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "stable character iteration is not const-compatible"
    )
)]
fn is_supported_element_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|char| char.is_ascii_alphanumeric() || matches!(char, '_' | '-'))
}
