const CSV_DELIMITER: char = ',';
const CSV_QUOTE: char = '"';
const CSV_LINE_FEED: char = '\n';
const CSV_CARRIAGE_RETURN: char = '\r';

struct BoundedCsvBuffer {
    output: String,
    max_bytes: usize,
}

impl BoundedCsvBuffer {
    const fn new(max_bytes: usize) -> Self {
        Self {
            output: String::new(),
            max_bytes,
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "String::push mutates heap allocation and cannot be const fn"
        )
    )]
    fn append_char(&mut self, character: char) -> Result<(), super::RuntimePortError> {
        let next_bytes = self.output.len().saturating_add(character.len_utf8());
        if next_bytes > self.max_bytes {
            return Err(super::RuntimePortError::PayloadTooLarge {
                bytes: next_bytes,
                max: self.max_bytes,
            });
        }
        self.output.push(character);
        Ok(())
    }

    fn append_value(&mut self, value: &str) -> Result<(), super::RuntimePortError> {
        let is_quoted = value.contains(CSV_DELIMITER)
            || value.contains(CSV_QUOTE)
            || value.contains(CSV_LINE_FEED)
            || value.contains(CSV_CARRIAGE_RETURN);
        if is_quoted {
            self.append_char(CSV_QUOTE)?;
        }
        for character in value.chars() {
            self.append_char(character)?;
            if is_quoted && character == CSV_QUOTE {
                self.append_char(CSV_QUOTE)?;
            }
        }
        if is_quoted {
            self.append_char(CSV_QUOTE)?;
        }
        Ok(())
    }

    fn append_record<I, S>(&mut self, values: I) -> Result<(), super::RuntimePortError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        for (column_index, value) in values.into_iter().enumerate() {
            if column_index > 0 {
                self.append_char(CSV_DELIMITER)?;
            }
            self.append_value(value.as_ref())?;
        }
        self.append_char(CSV_LINE_FEED)
    }

    fn into_string(self) -> String {
        self.output
    }
}

/// Functional core: serialize a planned runtime table as bounded CSV text.
pub fn render_runtime_table_csv(
    plan: &super::RuntimeTableExportPlan,
    table: &crate::RuntimeTable,
) -> Result<seaglass_platform_core::download::payload::Exported<String>, super::RuntimePortError> {
    render_runtime_table_csv_with_limit(plan, table, super::MAX_RUNTIME_EXPORT_PAYLOAD_BYTES)
}

pub(super) fn render_runtime_table_csv_with_limit(
    plan: &super::RuntimeTableExportPlan,
    table: &crate::RuntimeTable,
    max_bytes: usize,
) -> Result<seaglass_platform_core::download::payload::Exported<String>, super::RuntimePortError> {
    debug_assert!(max_bytes > 0);
    debug_assert!(!plan.column_names.is_empty());
    super::validate_export_plan_matches_table(plan, table)?;
    if plan
        .column_names
        .iter()
        .any(|name| seaglass_platform_core::download::payload::csv_formula_leading(name))
    {
        if let Some(index) = seaglass_platform_core::download::payload::csv_escaped_header_collision(
            plan.column_names.iter().map(String::as_str),
        ) {
            return Err(super::RuntimePortError::EscapedHeaderCollision { index });
        }
    }
    let mut buffer = BoundedCsvBuffer::new(max_bytes);
    buffer.append_record(
        plan.column_names
            .iter()
            .map(|name| seaglass_platform_core::download::payload::escape_csv_formula_field(name)),
    )?;

    let row_count = usize::try_from(table.row_count()).map_err(|_| {
        super::RuntimePortError::RowCountOutOfRange {
            count: u64::from(table.row_count()),
            max: super::MAX_RUNTIME_EXPORT_ROW_COUNT,
        }
    })?;
    for row_index in 0..row_count {
        buffer.append_record(table.columns().iter().map(|column| {
            match column.values().get(row_index) {
                Some(crate::RuntimeValue::Text(text)) => {
                    seaglass_platform_core::download::payload::escape_csv_formula_field(text)
                }
                Some(crate::RuntimeValue::Null) | None => std::borrow::Cow::Borrowed(""),
                Some(value) => std::borrow::Cow::Owned(value.as_display_text()),
            }
        }))?;
    }
    Ok(seaglass_platform_core::download::payload::Exported::csv(
        buffer.into_string(),
        seaglass_platform_core::download::payload::CsvFormulaPolicy::Escape,
    ))
}
