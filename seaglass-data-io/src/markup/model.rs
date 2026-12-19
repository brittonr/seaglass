const INVALID_ELEMENT_NAME: &str = "unsupported generated XML element name";
pub(super) const NO_COLUMNS: &str = "generated XML dataset has no columns";
const DUPLICATE_COLUMNS: &str = "generated XML dataset has duplicate columns";
const DUPLICATE_ROW_CELL: &str = "generated XML row has duplicate columns";
const UNKNOWN_ROW_CELL: &str = "generated XML row references an unknown column";
const SIMPLE_COLUMN_NAMES: &str = "generated XML column names must be simple element names";
const INVALID_ATTRIBUTE_REFERENCE: &str = "invalid XML attribute reference";
const XML_DECLARATION_FIELD_LIMIT: usize = 3;

#[derive(Debug, thiserror::Error)]
pub enum GeneratedXmlError {
    #[error("only Seaglass-generated XML datasets are supported as XML sources: {0}")]
    UnsupportedShape(String),

    /// A mapped external source whose row/column mapping or XML shape the reader refuses.
    /// External XML is supported, so the reason stands alone instead of claiming the source
    /// must be a generated dataset.
    #[error("mapped XML source: {0}")]
    Mapped(String),

    #[error("Failed to parse generated XML: {0}")]
    Parse(String),

    #[error("Failed to build XML DataFrame: {0}")]
    DataFrame(String),

    /// XML text or an attribute contains a character that XML 1.0 cannot represent.
    #[error("XML 1.0 cannot represent character {character:?}")]
    InvalidCharacter {
        /// Rejected Unicode scalar value.
        character: char,
    },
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

pub(super) fn element_name(bytes: &[u8]) -> Result<&str, GeneratedXmlError> {
    let name =
        std::str::from_utf8(bytes).map_err(|error| GeneratedXmlError::Parse(error.to_string()))?;
    debug_assert_eq!(name.as_bytes(), bytes);
    if !is_supported_element_name(name) {
        return Err(invalid_shape(INVALID_ELEMENT_NAME));
    }
    debug_assert!(!name.is_empty(), "validated element name should not be empty");
    Ok(name)
}

// Ignored metadata follows XML 1.0 Name syntax, not the stricter column grammar.
// https://www.w3.org/TR/xml/#NT-NameStartChar ([4], [4a], [5]).
pub(super) fn validate_metadata_element_name(bytes: &[u8]) -> Result<(), GeneratedXmlError> {
    let name = std::str::from_utf8(bytes)
        .map_err(|error| GeneratedXmlError::Parse(error.to_string()))?;
    let mut characters = name.chars();
    if !characters.next().is_some_and(is_xml_name_start)
        || !characters.all(|character| is_xml_name_start(character) || matches!(
            character, '-' | '.' | '0'..='9' | '\u{b7}' | '\u{300}'..='\u{36f}' | '\u{203f}'..='\u{2040}'
        ))
    {
        return Err(GeneratedXmlError::Parse("invalid XML metadata element name".to_string()));
    }
    Ok(())
}

const fn is_xml_name_start(character: char) -> bool {
    matches!(character,
        ':' | 'A'..='Z' | '_' | 'a'..='z'
        | '\u{c0}'..='\u{d6}' | '\u{d8}'..='\u{f6}' | '\u{f8}'..='\u{2ff}'
        | '\u{370}'..='\u{37d}' | '\u{37f}'..='\u{1fff}' | '\u{200c}'..='\u{200d}'
        | '\u{2070}'..='\u{218f}' | '\u{2c00}'..='\u{2fef}' | '\u{3001}'..='\u{d7ff}'
        | '\u{f900}'..='\u{fdcf}' | '\u{fdf0}'..='\u{fffd}' | '\u{10000}'..='\u{effff}'
    )
}

// XML 1.0 S is narrower than Unicode White_Space or ASCII whitespace.
pub(super) fn is_xml_whitespace(value: &[u8]) -> bool {
    value.iter().all(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
}

pub(super) struct XmlAttribute<'a> {
    pub(super) key: &'a str,
    pub(super) value: &'a str,
    pub(super) remaining: &'a str,
}

// Consumers validate allowed keys and values; this enforces spacing and quoting.
pub(super) fn next_xml_attribute(
    remaining: &str,
) -> Result<Option<XmlAttribute<'_>>, GeneratedXmlError> {
    let invalid = || GeneratedXmlError::Parse("invalid XML attribute syntax".to_string());
    let trimmed = remaining.trim_start_matches([' ', '\t', '\r', '\n']);
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.len() == remaining.len() {
        return Err(invalid());
    }
    let (key, rest) = trimmed.split_once('=').ok_or_else(invalid)?;
    let key = key.trim_end_matches([' ', '\t', '\r', '\n']);
    if key.is_empty() {
        return Err(invalid());
    }
    let rest = rest.trim_start_matches([' ', '\t', '\r', '\n']);
    let (quote, rest) = rest.split_at_checked(1)
        .filter(|(quote, _)| matches!(*quote, "'" | "\""))
        .ok_or_else(invalid)?;
    let (value, remaining) = rest.split_once(quote).ok_or_else(invalid)?;
    Ok(Some(XmlAttribute { key, value, remaining }))
}

pub(super) fn validate_xml_declaration(
    declaration: &quick_xml::events::BytesDecl<'_>,
) -> Result<(), GeneratedXmlError> {
    let invalid = || GeneratedXmlError::Parse("invalid XML declaration".to_string());
    let raw = std::str::from_utf8(declaration.as_ref())
        .map_err(|error| GeneratedXmlError::Parse(error.to_string()))?;
    let mut remaining = raw.strip_prefix("xml").ok_or_else(invalid)?;
    let mut version_seen = false;
    let mut encoding_seen = false;
    let mut standalone_seen = false;
    for _ in 0..=XML_DECLARATION_FIELD_LIMIT {
        let Some(attribute) = next_xml_attribute(remaining)? else {
            remaining = "";
            break;
        };
        let key = attribute.key;
        let value = attribute.value;
        match key {
            "version" if !version_seen && value.strip_prefix("1.").is_some_and(|minor| {
                !minor.is_empty() && minor.bytes().all(|byte| byte.is_ascii_digit())
            }) => version_seen = true,
            "encoding" if version_seen && !encoding_seen && !standalone_seen
                && is_xml_encoding_name(value) => encoding_seen = true,
            "standalone" if version_seen && !standalone_seen
                && matches!(value, "yes" | "no") => standalone_seen = true,
            _ => return Err(invalid()),
        }
        remaining = attribute.remaining;
    }
    if !version_seen || !remaining.is_empty() {
        return Err(invalid());
    }
    Ok(())
}

fn is_xml_encoding_name(value: &str) -> bool {
    value.as_bytes().split_first().is_some_and(|(first, rest)| {
        first.is_ascii_alphabetic() && rest.iter().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')
        })
    })
}

pub(super) fn validate_xml_text_byte(
    value: &str,
    index: usize,
    byte: u8,
) -> Result<(), GeneratedXmlError> {
    debug_assert_eq!(value.as_bytes().get(index), Some(&byte));
    match byte {
        b'\0'..=b'\x08' | b'\x0b'..=b'\x0c' | b'\x0e'..=b'\x1f' => {
            return Err(GeneratedXmlError::InvalidCharacter { character: char::from(byte) });
        }
        // UTF-8 strings exclude surrogates; only these non-ASCII scalars are forbidden.
        b'\xef' => {
            if let Some(character @ ('\u{fffe}' | '\u{ffff}')) = value[index..].chars().next() {
                return Err(GeneratedXmlError::InvalidCharacter { character });
            }
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn validate_xml_text(value: &str) -> Result<(), GeneratedXmlError> {
    for (offset, byte) in value.bytes().enumerate() {
        validate_xml_text_byte(value, offset, byte)?;
    }
    Ok(())
}

// Comments contain literal text; character references must not be expanded.
pub(super) fn validate_xml_comment(comment: &[u8]) -> Result<(), GeneratedXmlError> {
    let raw = std::str::from_utf8(comment)
        .map_err(|error| GeneratedXmlError::Parse(error.to_string()))?;
    validate_xml_text(raw)
}

// Validate ignored attribute values without allocating a decoded string.
pub(super) fn validate_xml_attribute(value: &[u8]) -> Result<(), GeneratedXmlError> {
    let raw = std::str::from_utf8(value)
        .map_err(|error| GeneratedXmlError::Parse(error.to_string()))?;
    for (offset, byte) in raw.bytes().enumerate() {
        validate_xml_text_byte(raw, offset, byte)?;
        if byte == b'<' {
            return Err(GeneratedXmlError::Parse(
                "XML attribute values must not contain literal '<'".to_string(),
            ));
        }
    }
    for part in raw.split('&').skip(1) {
        let (reference, _) = part.split_once(';').ok_or_else(|| {
            GeneratedXmlError::Parse(INVALID_ATTRIBUTE_REFERENCE.to_string())
        })?;
        validate_attribute_reference(reference)?;
    }
    Ok(())
}

fn validate_attribute_reference(reference: &str) -> Result<(), GeneratedXmlError> {
    if quick_xml::escape::resolve_xml_entity(reference).is_some() {
        return Ok(());
    }
    let number = reference.strip_prefix('#').ok_or_else(|| {
        GeneratedXmlError::Parse(INVALID_ATTRIBUTE_REFERENCE.to_string())
    })?;
    let (digits, radix) = number.strip_prefix('x').map_or((number, 10), |hex| (hex, 16));
    // Rust accepts leading '+' in integers; XML character references do not.
    if digits.starts_with('+') {
        return Err(GeneratedXmlError::Parse(INVALID_ATTRIBUTE_REFERENCE.to_string()));
    }
    let character = u32::from_str_radix(digits, radix)
        .ok()
        .and_then(char::from_u32)
        .ok_or_else(|| GeneratedXmlError::Parse(INVALID_ATTRIBUTE_REFERENCE.to_string()))?;
    validate_xml_text(character.encode_utf8(&mut [0; 4]))
}

// Check raw text before references decode or comment-separated cell text joins.
pub(super) fn reject_raw_cdata_terminator(text: &[u8]) -> Result<(), GeneratedXmlError> {
    if text.windows(3).any(|window| window == b"]]>") {
        return Err(GeneratedXmlError::Parse(
            "XML character data must not contain ']]>'".to_string(),
        ));
    }
    Ok(())
}

// Normalize raw CR/CRLF before decoding references; &#13; remains cell data.
pub(super) fn append_xml_text(
    cell: &mut String,
    text: quick_xml::events::BytesText<'_>,
    max_bytes: usize,
) -> Result<(), GeneratedXmlError> {
    // Both callers read from UTF-8 strings, not encoding-dependent byte streams.
    let raw = std::str::from_utf8(text.as_ref())
        .map_err(|error| GeneratedXmlError::Parse(error.to_string()))?;
    for (index, part) in raw.split('\r').enumerate() {
        let after_cr = index > 0;
        let part = if after_cr { part.strip_prefix('\n').unwrap_or(part) } else { part };
        let decoded = quick_xml::escape::unescape(part)
            .map_err(|error| GeneratedXmlError::Parse(error.to_string()))?;
        if cell.len().saturating_add(usize::from(after_cr)).saturating_add(decoded.len()) > max_bytes {
            return Err(invalid_shape("XML cell byte budget exceeded"));
        }
        validate_xml_text(decoded.as_ref())?;
        if after_cr {
            cell.push('\n');
        }
        cell.push_str(decoded.as_ref());
    }
    Ok(())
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
