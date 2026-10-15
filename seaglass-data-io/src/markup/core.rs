const XML_EVENT_LIMIT_OVERHEAD: usize = 1;
const DATASET_ELEMENT: &str = "dataset";
const METADATA_ELEMENT: &str = "metadata";
const DATA_ELEMENT: &str = "data";
const ROW_ELEMENT: &str = "row";
const COLUMN_COUNT_ELEMENT: &str = "column_count";
const ROW_COUNT_ELEMENT: &str = "row_count";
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
    reader.config_mut().trim_text(true);

    let max_event_count = xml.len().saturating_add(XML_EVENT_LIMIT_OVERHEAD);
    debug_assert!(max_event_count > 0, "event bound includes EOF overhead");
    let mut parser = TableParser::new(max_event_count);
    debug_assert_eq!(parser.max_column_count, max_event_count);

    for _event_index in 0..max_event_count {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Start(event)) => parser.handle_start(event)?,
            Ok(quick_xml::events::Event::Empty(event)) => parser.handle_empty(event)?,
            Ok(quick_xml::events::Event::Text(text)) => parser.handle_text(text)?,
            Ok(quick_xml::events::Event::End(event)) => {
                if parser.handle_end(event)? {
                    break;
                }
            }
            Ok(quick_xml::events::Event::Eof) => break,
            Ok(
                quick_xml::events::Event::Decl(_)
                | quick_xml::events::Event::Comment(_)
                | quick_xml::events::Event::CData(_)
                | quick_xml::events::Event::PI(_)
                | quick_xml::events::Event::DocType(_),
            ) => {}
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
    write_metadata(&mut writer, table)?;
    write_rows(&mut writer, table)?;
    write_end(&mut writer, DATASET_ELEMENT)?;

    String::from_utf8(writer.into_inner())
        .map_err(|error| super::model::GeneratedXmlError::Parse(error.to_string()))
}

struct TableParser {
    has_seen_dataset: bool,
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
        if self.in_metadata_depth > 0 {
            self.in_metadata_depth = self.in_metadata_depth.saturating_add(1);
            return Ok(());
        }

        let name = super::model::element_name(event.name().as_ref())?;
        match name.as_str() {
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
                self.current_field = Some(field.to_string());
                self.current_value.clear();
                self.table.remember_column(field);
            }
            _ => return Err(super::model::invalid_shape(UNSUPPORTED_NESTED_ELEMENT)),
        }
        Ok(())
    }

    fn handle_empty(
        &mut self,
        event: quick_xml::events::BytesStart<'_>,
    ) -> Result<(), super::model::GeneratedXmlError> {
        if self.in_metadata_depth > 0 {
            return Ok(());
        }

        let name = super::model::element_name(event.name().as_ref())?;
        if !self.is_in_row {
            return self.handle_empty_section(name.as_str());
        }

        validate_empty_cell_attributes(&event)?;
        self.table.remember_column(name.as_str());
        insert_cell(&mut self.current_row, name, None, self.max_column_count)
    }

    fn handle_text(
        &mut self,
        text: quick_xml::events::BytesText<'_>,
    ) -> Result<(), super::model::GeneratedXmlError> {
        if self.in_metadata_depth > 0 {
            return Ok(());
        }
        if self.current_field.is_some() {
            let decoded = text
                .unescape()
                .map_err(|error| super::model::GeneratedXmlError::Parse(error.to_string()))?;
            self.current_value.push_str(decoded.as_ref());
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

        let name = super::model::element_name(event.name().as_ref())?;
        match name.as_str() {
            DATASET_ELEMENT => Ok(true),
            DATA_ELEMENT if self.is_in_data && !self.is_in_row => {
                self.is_in_data = false;
                Ok(false)
            }
            ROW_ELEMENT if self.is_in_row && self.current_field.is_none() => {
                self.table.push_row(std::mem::take(&mut self.current_row));
                self.is_in_row = false;
                Ok(false)
            }
            field if self.current_field.as_deref() == Some(field) => {
                insert_cell(
                    &mut self.current_row,
                    field.to_string(),
                    Some(self.current_value.clone()),
                    self.max_column_count,
                )?;
                self.current_field = None;
                self.current_value.clear();
                Ok(false)
            }
            _ => Err(super::model::invalid_shape(UNEXPECTED_CLOSING_ELEMENT)),
        }
    }

    fn finish(self) -> Result<super::model::GeneratedXmlTable, super::model::GeneratedXmlError> {
        if !self.has_seen_dataset || !self.has_seen_metadata || !self.has_seen_data {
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

fn write_metadata(
    writer: &mut quick_xml::Writer<Vec<u8>>,
    table: &super::model::GeneratedXmlTable,
) -> Result<(), super::model::GeneratedXmlError> {
    write_start(writer, METADATA_ELEMENT)?;
    write_metadata_count(writer, COLUMN_COUNT_ELEMENT, table.columns().len())?;
    write_metadata_count(writer, ROW_COUNT_ELEMENT, table.rows().len())?;
    write_end(writer, METADATA_ELEMENT)
}

fn write_metadata_count(
    writer: &mut quick_xml::Writer<Vec<u8>>,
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
            write_cell(writer, row, column_name)?;
        }
        write_end(writer, ROW_ELEMENT)?;
    }
    write_end(writer, DATA_ELEMENT)
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "XML writer and row lookup APIs are runtime-only"
    )
)]
fn write_cell(
    writer: &mut quick_xml::Writer<Vec<u8>>,
    row: &super::model::GeneratedXmlRow,
    column_name: &str,
) -> Result<(), super::model::GeneratedXmlError> {
    debug_assert!(!column_name.is_empty(), "column name should be present");
    match row.value_for(column_name) {
        Some(Some(value)) => write_text_element(
            writer,
            TextElement {
                name: column_name,
                value,
            },
        ),
        Some(None) | None => write_null_element(writer, column_name),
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

fn write_text_element(
    writer: &mut quick_xml::Writer<Vec<u8>>,
    element: TextElement<'_>,
) -> Result<(), super::model::GeneratedXmlError> {
    debug_assert!(!element.name.is_empty(), "element name should be present");
    debug_assert!(element.value.is_char_boundary(element.value.len()));
    write_start(writer, element.name)?;
    writer
        .write_event(quick_xml::events::Event::Text(
            quick_xml::events::BytesText::new(element.value),
        ))
        .map_err(|error| super::model::GeneratedXmlError::Parse(error.to_string()))?;
    write_end(writer, element.name)
}

fn write_start(
    writer: &mut quick_xml::Writer<Vec<u8>>,
    element_name: &str,
) -> Result<(), super::model::GeneratedXmlError> {
    writer
        .write_event(quick_xml::events::Event::Start(
            quick_xml::events::BytesStart::new(element_name),
        ))
        .map_err(|error| super::model::GeneratedXmlError::Parse(error.to_string()))
}

fn write_end(
    writer: &mut quick_xml::Writer<Vec<u8>>,
    element_name: &str,
) -> Result<(), super::model::GeneratedXmlError> {
    writer
        .write_event(quick_xml::events::Event::End(
            quick_xml::events::BytesEnd::new(element_name),
        ))
        .map_err(|error| super::model::GeneratedXmlError::Parse(error.to_string()))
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
