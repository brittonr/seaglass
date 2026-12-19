const XML_EVENT_LIMIT_OVERHEAD: usize = 1;
pub(super) const DATASET_ELEMENT: &str = "dataset";
const METADATA_ELEMENT: &str = "metadata";
pub(super) const DATA_ELEMENT: &str = "data";
pub(super) const ROW_ELEMENT: &str = "row";
const COLUMN_COUNT_ELEMENT: &str = "column_count";
const ROW_COUNT_ELEMENT: &str = "row_count";
const SCHEMA_ELEMENT: &str = "schema";
const SCHEMA_COLUMN_ELEMENT: &str = "column";
const SCHEMA_COLUMN_ATTRIBUTE_LIMIT: usize = 2;
const NULL_ATTRIBUTE: &str = "null";
const NULL_ATTRIBUTE_BYTES: &[u8] = b"null";
const TRUE_ATTRIBUTE_VALUE: &str = "true";
const TRUE_ATTRIBUTE_BYTES: &[u8] = b"true";
const INCOMPLETE_DATASET: &str = "XML document is not a complete generated dataset";
const UNSUPPORTED_NESTED_ELEMENT: &str = "unsupported nested XML element";
const EMPTY_CELL_OUTSIDE_ROW: &str = "empty XML cells are only supported inside rows";
const EMPTY_CELL_NULL_MARKER: &str = "empty XML cells must use null=\"true\"";
const UNSUPPORTED_EMPTY_CELL_ATTRIBUTE: &str = "empty XML cells only support null=\"true\"";
const DUPLICATE_NULL_MARKER: &str = "empty XML cells must not repeat null markers";
const UNEXPECTED_CLOSING_ELEMENT: &str = "unexpected XML closing element";
const TOO_MANY_ROW_COLUMNS: &str = "generated XML row has too many columns";
const DUPLICATE_ROW_COLUMN: &str = "generated XML row has duplicate columns";

pub(super) fn parse_generated_xml_table(
    xml: &str,
) -> Result<super::model::GeneratedXmlTable, super::model::GeneratedXmlError> {
    let mut reader = quick_xml::Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    reader.config_mut().check_comments = true;

    let max_event_count = xml.len().saturating_add(XML_EVENT_LIMIT_OVERHEAD);
    debug_assert!(max_event_count > 0, "event bound includes EOF overhead");
    let mut parser = TableParser::new(max_event_count);
    debug_assert_eq!(parser.max_column_count, max_event_count);

    for event_index in 0..max_event_count {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Start(event)) => parser.handle_start(event)?,
            Ok(quick_xml::events::Event::Empty(event)) => parser.handle_empty(event)?,
            Ok(quick_xml::events::Event::Text(text)) => parser.handle_text(text)?,
            Ok(quick_xml::events::Event::End(event)) => {
                parser.handle_end(event)?;
            }
            Ok(quick_xml::events::Event::Eof) => break,
            Ok(quick_xml::events::Event::Decl(_)) if event_index != 0 => {
                return Err(super::model::GeneratedXmlError::Parse(
                    "XML declaration must be at the start of the document".to_string(),
                ));
            }
            Ok(quick_xml::events::Event::Decl(declaration)) => {
                super::model::validate_xml_declaration(&declaration)?;
            }
            Ok(quick_xml::events::Event::Comment(comment)) => super::model::validate_xml_comment(comment.as_ref())?,
            Ok(quick_xml::events::Event::CData(_) | quick_xml::events::Event::PI(_)) => {
                return Err(super::model::invalid_shape("XML CDATA and processing instructions are unsupported"));
            }
            Ok(quick_xml::events::Event::DocType(_)) => {
                return Err(super::model::invalid_shape("XML DTD and entity declarations are unsupported"));
            }
            Err(error) => return Err(super::model::GeneratedXmlError::Parse(error.to_string())),
        }
    }

    parser.finish()
}

pub(super) fn render_generated_xml_table(
    table: &super::model::GeneratedXmlTable,
) -> Result<String, super::model::GeneratedXmlError> {
    super::model::validate_table(table)?;

    let buffer = Vec::new();
    let mut writer = quick_xml::Writer::new(buffer);
    write_start(&mut writer, DATASET_ELEMENT)?;
    write_generated_xml_metadata(
        &mut writer,
        table.columns().iter().map(String::as_str),
        Some(table.rows().len()),
    )?;
    write_rows(&mut writer, table)?;
    write_end(&mut writer, DATASET_ELEMENT)?;

    String::from_utf8(writer.into_inner())
        .map_err(|error| super::model::GeneratedXmlError::Parse(error.to_string()))
}

struct TableParser {
    has_seen_dataset: bool,
    has_closed_dataset: bool,
    has_seen_metadata: bool,
    has_seen_data: bool,
    is_in_data: bool,
    in_metadata_depth: usize,
    is_in_row: bool,
    current_field: Option<String>,
    current_value: String,
    current_row: super::model::GeneratedXmlRow,
    table: super::model::GeneratedXmlTable,
    max_column_count: usize,
}

impl TableParser {
    fn new(max_column_count: usize) -> Self {
        debug_assert!(max_column_count > 0, "column bound should be positive");
        debug_assert_eq!(
            max_column_count
                .saturating_sub(XML_EVENT_LIMIT_OVERHEAD)
                .saturating_add(XML_EVENT_LIMIT_OVERHEAD),
            max_column_count
        );
        Self {
            has_seen_dataset: false,
            has_closed_dataset: false,
            has_seen_metadata: false,
            has_seen_data: false,
            is_in_data: false,
            in_metadata_depth: 0,
            is_in_row: false,
            current_field: None,
            current_value: String::new(),
            current_row: super::model::GeneratedXmlRow::default(),
            table: super::model::GeneratedXmlTable::default(),
            max_column_count,
        }
    }

    fn handle_start(
        &mut self,
        event: quick_xml::events::BytesStart<'_>,
    ) -> Result<(), super::model::GeneratedXmlError> {
        if event.attributes().next().is_some() {
            return Err(super::model::invalid_shape("generated XML start elements do not accept attributes"));
        }
        if self.in_metadata_depth > 0 {
            super::model::validate_metadata_element_name(event.name().as_ref())?;
            self.in_metadata_depth = self.in_metadata_depth.saturating_add(1);
            return Ok(());
        }

        let qualified_name = event.name();
        let name = super::model::element_name(qualified_name.as_ref())?;
        match name {
            DATASET_ELEMENT if self.can_start_dataset() => self.has_seen_dataset = true,
            METADATA_ELEMENT if self.can_start_metadata() => {
                self.has_seen_metadata = true;
                self.in_metadata_depth = 1;
            }
            DATA_ELEMENT if self.can_start_data() => {
                self.has_seen_data = true;
                self.is_in_data = true;
            }
            ROW_ELEMENT if self.is_in_data && !self.is_in_row => {
                self.is_in_row = true;
                self.current_row = super::model::GeneratedXmlRow::default();
            }
            field if self.is_in_row && self.current_field.is_none() => {
                self.table.remember_column(field);
                self.current_field = Some(name.to_string());
            }
            _ => return Err(super::model::invalid_shape(UNSUPPORTED_NESTED_ELEMENT)),
        }
        Ok(())
    }

    fn handle_empty(
        &mut self,
        event: quick_xml::events::BytesStart<'_>,
    ) -> Result<(), super::model::GeneratedXmlError> {
        if !self.is_in_row && event.attributes().next().is_some() {
            if self.in_metadata_depth != 2
                || event.name().as_ref() != SCHEMA_COLUMN_ELEMENT.as_bytes()
            {
                return Err(super::model::invalid_shape(
                    "generated XML section elements do not accept attributes",
                ));
            }
            let name = validate_schema_column_attributes(&event)?;
            if self
                .table
                .columns()
                .iter()
                .any(|column| column == name.as_ref())
            {
                return Err(super::model::invalid_shape(
                    "generated XML schema has duplicate columns",
                ));
            }
            self.table.columns.push(name.into_owned());
        }
        if self.in_metadata_depth > 0 {
            super::model::validate_metadata_element_name(event.name().as_ref())?;
            return Ok(());
        }

        if self.current_field.is_some() {
            return Err(super::model::invalid_shape(UNSUPPORTED_NESTED_ELEMENT));
        }

        let qualified_name = event.name();
        let name = super::model::element_name(qualified_name.as_ref())?;
        if !self.is_in_row {
            return self.handle_empty_section(name);
        }

        validate_empty_cell_attributes(&event)?;
        self.table.remember_column(name);
        insert_cell(&mut self.current_row, name.to_string(), None, self.max_column_count)
    }

    fn handle_text(
        &mut self,
        text: quick_xml::events::BytesText<'_>,
    ) -> Result<(), super::model::GeneratedXmlError> {
        super::model::reject_raw_cdata_terminator(text.as_ref())?;
        if !self.has_seen_dataset || self.has_closed_dataset {
            if super::model::is_xml_whitespace(text.as_ref()) {
                return Ok(());
            }
            return Err(super::model::invalid_shape("XML mixed content is unsupported"));
        }
        if self.in_metadata_depth == 0 && self.current_field.is_some() {
            return super::model::append_xml_text(&mut self.current_value, text, usize::MAX);
        }
        let decoded = text
            .unescape()
            .map_err(|error| super::model::GeneratedXmlError::Parse(error.to_string()))?;
        if self.in_metadata_depth > 0 {
            return super::model::validate_xml_text(decoded.as_ref());
        }
        if !super::model::is_xml_whitespace(decoded.as_bytes()) {
            return Err(super::model::invalid_shape("XML mixed content is unsupported"));
        }
        Ok(())
    }

    fn handle_end(
        &mut self,
        event: quick_xml::events::BytesEnd<'_>,
    ) -> Result<bool, super::model::GeneratedXmlError> {
        if self.in_metadata_depth > 0 {
            self.in_metadata_depth = self.in_metadata_depth.saturating_sub(1);
            return Ok(false);
        }

        // Matching a validated opening name also validates the closing name.
        match event.name().as_ref() {
            name if name == DATASET_ELEMENT.as_bytes() && self.has_seen_dataset && self.has_seen_data
                && !self.has_closed_dataset && !self.is_in_data && !self.is_in_row => {
                self.has_closed_dataset = true;
                Ok(true)
            }
            name if name == DATA_ELEMENT.as_bytes() && self.is_in_data && !self.is_in_row => {
                self.is_in_data = false;
                Ok(false)
            }
            name if name == ROW_ELEMENT.as_bytes() && self.is_in_row && self.current_field.is_none() => {
                self.table.push_row(std::mem::take(&mut self.current_row));
                self.is_in_row = false;
                Ok(false)
            }
            name => {
                let field = self.current_field.take()
                    .filter(|field| field.as_bytes() == name)
                    .ok_or_else(|| super::model::invalid_shape(UNEXPECTED_CLOSING_ELEMENT))?;
                insert_cell(
                    &mut self.current_row,
                    field,
                    Some(std::mem::take(&mut self.current_value)),
                    self.max_column_count,
                )?;
                Ok(false)
            }
        }
    }

    fn finish(self) -> Result<super::model::GeneratedXmlTable, super::model::GeneratedXmlError> {
        if !self.has_closed_dataset || !self.has_seen_metadata || !self.has_seen_data {
            return Err(super::model::invalid_shape(INCOMPLETE_DATASET));
        }
        if self.in_metadata_depth > 0 {
            return Err(super::model::invalid_shape(INCOMPLETE_DATASET));
        }
        if self.is_in_data {
            return Err(super::model::invalid_shape(INCOMPLETE_DATASET));
        }
        if self.is_in_row {
            return Err(super::model::invalid_shape(INCOMPLETE_DATASET));
        }
        if self.current_field.is_some() {
            return Err(super::model::invalid_shape(INCOMPLETE_DATASET));
        }
        super::model::validate_table(&self.table)?;
        Ok(self.table)
    }

    fn can_start_dataset(&self) -> bool {
        !self.has_seen_dataset
            && !self.has_seen_metadata
            && !self.has_seen_data
            && !self.is_in_data
            && !self.is_in_row
            && self.current_field.is_none()
    }

    fn can_start_metadata(&self) -> bool {
        self.has_seen_dataset
            && !self.has_seen_metadata
            && !self.has_seen_data
            && !self.is_in_data
            && !self.is_in_row
            && self.current_field.is_none()
    }

    fn can_start_data(&self) -> bool {
        self.has_seen_dataset
            && self.has_seen_metadata
            && !self.has_seen_data
            && !self.is_in_data
            && !self.is_in_row
            && self.current_field.is_none()
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::missing_const_fn,
            reason = "XML parser state mutation and string matching are runtime operations"
        )
    )]
    fn handle_empty_section(&mut self, name: &str) -> Result<(), super::model::GeneratedXmlError> {
        match name {
            METADATA_ELEMENT if self.can_start_metadata() => {
                self.has_seen_metadata = true;
                Ok(())
            }
            DATA_ELEMENT if self.can_start_data() => {
                self.has_seen_data = true;
                Ok(())
            }
            _ => Err(super::model::invalid_shape(EMPTY_CELL_OUTSIDE_ROW)),
        }
    }
}

/// Write ordered schema metadata to a generated XML dataset.
/// Column names must be unique; imported cell types remain nullable strings.
/// Pass `None` to omit final dataset counts while output is still being streamed.
/// With `Some(row_count)`, column names must describe the complete table schema.
///
/// # Errors
/// Returns [`super::GeneratedXmlError::UnsupportedShape`] for invalid column names
/// or [`super::GeneratedXmlError::Parse`] when the sink cannot be written.
/// Partial metadata may already be written; discard incomplete output on error.
pub fn write_generated_xml_metadata<'a, W: std::io::Write>(
    writer: &mut quick_xml::Writer<W>,
    column_names: impl ExactSizeIterator<Item = &'a str>,
    row_count: Option<usize>,
) -> Result<(), super::model::GeneratedXmlError> {
    write_start(writer, METADATA_ELEMENT)?;
    if let Some(row_count) = row_count {
        write_metadata_count(writer, COLUMN_COUNT_ELEMENT, column_names.len())?;
        write_metadata_count(writer, ROW_COUNT_ELEMENT, row_count)?;
    }
    write_start(writer, SCHEMA_ELEMENT)?;
    for name in column_names {
        super::model::validate_column_name(name)?;
        let mut column = quick_xml::events::BytesStart::new(SCHEMA_COLUMN_ELEMENT);
        column.push_attribute(("name", name));
        column.push_attribute(("type", "String"));
        writer
            .write_event(quick_xml::events::Event::Empty(column))
            .map_err(|error| super::model::GeneratedXmlError::Parse(error.to_string()))?;
    }
    write_end(writer, SCHEMA_ELEMENT)?;
    write_end(writer, METADATA_ELEMENT)
}

fn write_metadata_count<W: std::io::Write>(
    writer: &mut quick_xml::Writer<W>,
    element_name: &'static str,
    count: usize,
) -> Result<(), super::model::GeneratedXmlError> {
    let value = count.to_string();
    write_text_element(
        writer,
        TextElement {
            name: element_name,
            value: &value,
        },
    )
}

fn write_rows(
    writer: &mut quick_xml::Writer<Vec<u8>>,
    table: &super::model::GeneratedXmlTable,
) -> Result<(), super::model::GeneratedXmlError> {
    write_start(writer, DATA_ELEMENT)?;
    for row in table.rows() {
        write_start(writer, ROW_ELEMENT)?;
        for column_name in table.columns() {
            write_cell(
                writer,
                column_name,
                row.value_for(column_name).and_then(Option::as_deref),
            )?;
        }
        write_end(writer, ROW_ELEMENT)?;
    }
    write_end(writer, DATA_ELEMENT)
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "XML writer APIs are runtime-only"
    )
)]
pub(super) fn write_cell(
    writer: &mut quick_xml::Writer<Vec<u8>>,
    column_name: &str,
    value: Option<&str>,
) -> Result<(), super::model::GeneratedXmlError> {
    debug_assert!(!column_name.is_empty(), "column name should be present");
    match value {
        Some(value) => write_text_element(
            writer,
            TextElement {
                name: column_name,
                value,
            },
        ),
        None => write_null_element(writer, column_name),
    }
}

fn write_null_element(
    writer: &mut quick_xml::Writer<Vec<u8>>,
    column_name: &str,
) -> Result<(), super::model::GeneratedXmlError> {
    let mut element = quick_xml::events::BytesStart::new(column_name);
    element.push_attribute((NULL_ATTRIBUTE, TRUE_ATTRIBUTE_VALUE));
    writer
        .write_event(quick_xml::events::Event::Empty(element))
        .map_err(|error| super::model::GeneratedXmlError::Parse(error.to_string()))
}

struct TextElement<'a> {
    name: &'a str,
    value: &'a str,
}

fn write_text_element<W: std::io::Write>(
    writer: &mut quick_xml::Writer<W>,
    element: TextElement<'_>,
) -> Result<(), super::model::GeneratedXmlError> {
    debug_assert!(!element.name.is_empty(), "element name should be present");
    debug_assert!(element.value.is_char_boundary(element.value.len()));
    write_start(writer, element.name)?;
    write_escaped_text(writer, element.value)?;
    write_end(writer, element.name)
}

// Borrow text runs and replacement literals instead of staging an escaped cell string.
// XML 1.0 normalizes literal CR and CRLF. Character references retain cell data.
pub(super) fn write_escaped_text<W: std::io::Write>(
    writer: &mut quick_xml::Writer<W>,
    value: &str,
) -> Result<(), super::model::GeneratedXmlError> {
    let mut start = 0;
    for (index, byte) in value.bytes().enumerate() {
        super::model::validate_xml_text_byte(value, index, byte)?;
        let replacement = match byte {
            b'<' => "&lt;",
            b'>' => "&gt;",
            b'&' => "&amp;",
            b'\'' => "&apos;",
            b'"' => "&quot;",
            b'\r' => "&#13;",
            _ => continue,
        };
        // Only ASCII replacements split the string, preserving UTF-8 boundaries.
        debug_assert!(value.is_char_boundary(start) && value.is_char_boundary(index));
        if start < index {
            write_text_fragment(writer, &value[start..index])?;
        }
        write_text_fragment(writer, replacement)?;
        start = index + 1;
    }
    write_text_fragment(writer, &value[start..])
}

fn write_text_fragment<W: std::io::Write>(
    writer: &mut quick_xml::Writer<W>,
    escaped: &str,
) -> Result<(), super::model::GeneratedXmlError> {
    writer
        .write_event(quick_xml::events::Event::Text(
            quick_xml::events::BytesText::from_escaped(escaped),
        ))
        .map_err(|error| super::model::GeneratedXmlError::Parse(error.to_string()))
}

pub(super) fn write_start<W: std::io::Write>(
    writer: &mut quick_xml::Writer<W>,
    element_name: &str,
) -> Result<(), super::model::GeneratedXmlError> {
    writer
        .write_event(quick_xml::events::Event::Start(
            quick_xml::events::BytesStart::new(element_name),
        ))
        .map_err(|error| super::model::GeneratedXmlError::Parse(error.to_string()))
}

pub(super) fn write_end<W: std::io::Write>(
    writer: &mut quick_xml::Writer<W>,
    element_name: &str,
) -> Result<(), super::model::GeneratedXmlError> {
    writer
        .write_event(quick_xml::events::Event::End(
            quick_xml::events::BytesEnd::new(element_name),
        ))
        .map_err(|error| super::model::GeneratedXmlError::Parse(error.to_string()))
}

/// Read ordered schema names from generated metadata without granting attributes
/// to rows or other document sections. Types remain informational: XML cells are strings.
fn validate_schema_column_attributes<'a>(
    event: &'a quick_xml::events::BytesStart<'_>,
) -> Result<std::borrow::Cow<'a, str>, super::model::GeneratedXmlError> {
    let mut name = None;
    let mut dtype = false;
    let mut remaining = std::str::from_utf8(event.attributes_raw())
        .map_err(|error| super::model::GeneratedXmlError::Parse(error.to_string()))?;
    for _ in 0..=SCHEMA_COLUMN_ATTRIBUTE_LIMIT {
        let Some(attribute) = super::model::next_xml_attribute(remaining)? else {
            remaining = "";
            break;
        };
        if (attribute.key == "name" && name.is_some()) || (attribute.key == "type" && dtype) {
            return Err(super::model::GeneratedXmlError::Parse("duplicate XML schema attribute".to_string()));
        }
        if attribute.value.is_empty() {
            return Err(super::model::invalid_shape("XML schema attributes must be nonempty"));
        }
        match attribute.key {
            "name" => {
                name = Some(quick_xml::escape::unescape(attribute.value)
                    .map_err(|error| super::model::GeneratedXmlError::Parse(error.to_string()))?);
            }
            "type" => {
                super::model::validate_xml_attribute(attribute.value.as_bytes())?;
                dtype = true;
            }
            _ => return Err(super::model::invalid_shape("unsupported XML schema attribute")),
        }
        remaining = attribute.remaining;
    }
    if !remaining.is_empty() {
        return Err(super::model::GeneratedXmlError::Parse("too many XML schema attributes".to_string()));
    }
    let name = name.filter(|_| dtype).ok_or_else(|| {
        super::model::invalid_shape("XML schema column requires name and type")
    })?;
    super::model::validate_column_name(name.as_ref())?;
    Ok(name)
}

fn validate_empty_cell_attributes(
    event: &quick_xml::events::BytesStart<'_>,
) -> Result<(), super::model::GeneratedXmlError> {
    let mut has_seen_null_marker = false;
    for attribute in event.attributes() {
        let attribute =
            attribute.map_err(|error| super::model::GeneratedXmlError::Parse(error.to_string()))?;
        validate_null_attribute(&attribute, has_seen_null_marker)?;
        has_seen_null_marker = true;
    }
    require_null_marker(has_seen_null_marker)
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "quick-xml attribute access is a runtime parser operation"
    )
)]
fn validate_null_attribute(
    attribute: &quick_xml::events::attributes::Attribute<'_>,
    has_seen_null_marker: bool,
) -> Result<(), super::model::GeneratedXmlError> {
    if attribute.key.as_ref() != NULL_ATTRIBUTE_BYTES {
        return Err(super::model::invalid_shape(
            UNSUPPORTED_EMPTY_CELL_ATTRIBUTE,
        ));
    }
    if attribute.value.as_ref() != TRUE_ATTRIBUTE_BYTES {
        return Err(super::model::invalid_shape(EMPTY_CELL_NULL_MARKER));
    }
    if has_seen_null_marker {
        return Err(super::model::invalid_shape(DUPLICATE_NULL_MARKER));
    }
    Ok(())
}

fn require_null_marker(has_seen_null_marker: bool) -> Result<(), super::model::GeneratedXmlError> {
    if !has_seen_null_marker {
        return Err(super::model::invalid_shape(EMPTY_CELL_NULL_MARKER));
    }
    Ok(())
}

fn insert_cell(
    row: &mut super::model::GeneratedXmlRow,
    name: String,
    value: Option<String>,
    max_column_count: usize,
) -> Result<(), super::model::GeneratedXmlError> {
    if !row.has_cell(name.as_str()) && row.cells().len() >= max_column_count {
        return Err(super::model::invalid_shape(TOO_MANY_ROW_COLUMNS));
    }
    if row.has_cell(name.as_str()) {
        return Err(super::model::invalid_shape(DUPLICATE_ROW_COLUMN));
    }
    row.push_cell(super::model::GeneratedXmlCell::new(name, value));
    Ok(())
}
