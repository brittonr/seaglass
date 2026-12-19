use super::*;

const MAX_EXACT_XLSX_INTEGER: i64 = 9_007_199_254_740_991;

/// Worksheet XML is spooled to the approved output directory while the ZIP is
/// written directly to a staged sink. No complete workbook is held in memory.
pub(super) struct XlsxChunkWriter {
    target_path: RelativeOutputPath,
    temp_path: Option<RelativeOutputPath>,
    stage: Option<Box<dyn crate::streaming::io::SinkWrite>>,
    workbook: Option<rust_xlsxwriter::Workbook>,
    schema: Option<SchemaRef>,
    rows_written: usize,
    temporal: seaglass_data_io::sink::ExcelTemporalFormats,
    sheet_name: Option<String>,
}

impl XlsxChunkWriter {
    pub(super) fn new(target_path: RelativeOutputPath, sheet_name: Option<&str>) -> Self {
        Self {
            target_path,
            temp_path: None,
            stage: None,
            workbook: None,
            schema: None,
            rows_written: 0,
            temporal: seaglass_data_io::sink::ExcelTemporalFormats::default(),
            sheet_name: sheet_name
                .filter(|name| !name.is_empty())
                .map(str::to_owned),
        }
    }

    fn abort_temp_output(&mut self) -> Result<(), ExecutorError> {
        drop(self.workbook.take());
        drop(self.stage.take());
        if let Some(temp_path) = self.temp_path.take() {
            cleanup_streaming_temp_file(&temp_path)?;
        }
        Ok(())
    }

    fn start(&mut self, chunk: &DataFrame) -> Result<(), ExecutorError> {
        let (temp_path, file) = create_streaming_temp_file(&self.target_path)?;
        self.temp_path = Some(temp_path);
        self.stage = Some(file);
        let output =
            validate_default_output_path(&self.target_path, STREAMING_SINK_DENY_OVERWRITE)?;
        let parent = output.parent().ok_or_else(|| {
            ExecutorError::IoError("XLSX output has no authorized parent directory".to_string())
        })?;
        let mut workbook = rust_xlsxwriter::Workbook::new();
        workbook.set_tempdir(parent).map_err(|error| {
            ExecutorError::IoError(format!("Failed to prepare XLSX worksheet storage: {error}"))
        })?;
        let sheet = match self.sheet_name.as_deref() {
            Some(name) => {
                seaglass_data_io::sink::validate_worksheet_name(name).map_err(|reason| {
                    ExecutorError::Configuration(format!("Invalid Excel sheet name: {reason}"))
                })?;
                workbook
                    .add_worksheet_with_constant_memory()
                    .set_name(name)
                    .map_err(|error| {
                        ExecutorError::Configuration(format!("Invalid Excel sheet name: {error}"))
                    })?
            }
            None => workbook.add_worksheet_with_constant_memory(),
        };
        for (index, column) in chunk.columns().iter().enumerate() {
            sheet
                .write_string(0, index as u16, column.name().as_str())
                .map_err(|error| {
                    ExecutorError::DataLoading(format!("Failed to write XLSX header: {error}"))
                })?;
        }
        self.schema = Some(chunk.schema().clone());
        self.workbook = Some(workbook);
        Ok(())
    }

    fn write_rows(&mut self, chunk: &DataFrame) -> Result<(), ExecutorError> {
        let sheet = self
            .workbook
            .as_mut()
            .expect("XLSX worksheet initialized")
            .worksheet_from_index(0)
            .map_err(|error| {
                ExecutorError::DataLoading(format!("Failed to access XLSX worksheet: {error}"))
            })?;
        for row in 0..chunk.height() {
            let sheet_row = (self.rows_written + row + 1) as u32;
            for (col, column) in chunk.columns().iter().enumerate() {
                let value = column.get(row).map_err(|error| {
                    ExecutorError::DataLoading(format!("Failed to read XLSX cell: {error}"))
                })?;
                write_xlsx_cell(sheet, sheet_row, col as u16, value, &self.temporal)?;
            }
        }
        self.rows_written += chunk.height();
        Ok(())
    }
}

impl Drop for XlsxChunkWriter {
    fn drop(&mut self) {
        if let Err(error) = self.abort_temp_output() {
            tracing::warn!("Failed to remove abandoned XLSX streaming output: {error}");
        }
    }
}

fn write_xlsx_cell(
    sheet: &mut rust_xlsxwriter::Worksheet,
    row: u32,
    column: u16,
    value: AnyValue<'_>,
    temporal: &seaglass_data_io::sink::ExcelTemporalFormats,
) -> Result<(), ExecutorError> {
    let typed = temporal
        .write(sheet, (row, column), &value)
        .map_err(|error| {
            ExecutorError::DataLoading(format!("Failed to write XLSX cell: {error}"))
        })?;
    if typed {
        return Ok(());
    }
    let result = match value {
        AnyValue::Null => return Ok(()),
        AnyValue::Boolean(value) => sheet.write_boolean(row, column, value),
        AnyValue::Int8(value) => sheet.write_number(row, column, f64::from(value)),
        AnyValue::Int16(value) => sheet.write_number(row, column, f64::from(value)),
        AnyValue::Int32(value) => sheet.write_number(row, column, f64::from(value)),
        AnyValue::Int64(value)
            if (-MAX_EXACT_XLSX_INTEGER..=MAX_EXACT_XLSX_INTEGER).contains(&value) =>
        {
            sheet.write_number(row, column, value as f64)
        }
        AnyValue::UInt8(value) => sheet.write_number(row, column, f64::from(value)),
        AnyValue::UInt16(value) => sheet.write_number(row, column, f64::from(value)),
        AnyValue::UInt32(value) => sheet.write_number(row, column, f64::from(value)),
        AnyValue::UInt64(value) if value <= MAX_EXACT_XLSX_INTEGER as u64 => {
            sheet.write_number(row, column, value as f64)
        }
        AnyValue::Float32(value) if value.is_finite() => {
            sheet.write_number(row, column, f64::from(value))
        }
        AnyValue::Float64(value) if value.is_finite() => sheet.write_number(row, column, value),
        AnyValue::String(value) => sheet.write_string(row, column, value),
        AnyValue::StringOwned(value) => sheet.write_string(row, column, value.as_str()),
        // Temporal values Excel cannot display as dates (timezone-aware, outside the
        // 1900 date system) read as calendar text, never as their raw encoding.
        AnyValue::Date(_)
        | AnyValue::Datetime(..)
        | AnyValue::DatetimeOwned(..)
        | AnyValue::Time(_) => sheet.write_string(row, column, value.to_string()),
        _ => {
            return Err(ExecutorError::UnsupportedFormat(
                "XLSX streaming sink requires exact finite scalar, date, or string cells"
                    .to_string(),
            ))
        }
    };
    result
        .map(|_| ())
        .map_err(|error| ExecutorError::DataLoading(format!("Failed to write XLSX cell: {error}")))
}

impl ChunkWriter for XlsxChunkWriter {
    fn write_chunk(&mut self, chunk: &DataFrame) -> Result<(), ExecutorError> {
        let result = (|| {
            if let Some(schema) = &self.schema {
                if chunk.schema() != schema {
                    return Err(ExecutorError::DataLoading(
                        "XLSX streaming chunks must have the same schema".to_string(),
                    ));
                }
            } else {
                self.start(chunk)?;
            }
            self.write_rows(chunk)
        })();
        if result.is_err() {
            self.abort_temp_output()?;
        }
        result
    }

    fn finalize(self: Box<Self>) -> Result<(), ExecutorError> {
        self.prepare()?.commit()
    }

    fn prepare(mut self: Box<Self>) -> Result<PreparedFileOutput, ExecutorError> {
        let mut workbook = self.workbook.take().ok_or_else(|| {
            ExecutorError::DataLoading("Cannot prepare XLSX stream without chunks".to_string())
        })?;
        let file = self.stage.take().ok_or_else(|| {
            ExecutorError::IoError("XLSX streaming writer lost staged output".to_string())
        })?;
        let sync_file = file.try_clone().map_err(ExecutorError::from)?;
        // Pass the stage directly: dropping a BufWriter can silently discard
        // the last ZIP bytes when flushing fails.
        workbook.save_to_writer(file).map_err(|error| {
            ExecutorError::DataLoading(format!("Failed to finish XLSX stream: {error}"))
        })?;
        sync_file.sync_all().map_err(|error| {
            ExecutorError::IoError(format!("Failed to sync XLSX stream: {error}"))
        })?;
        drop(sync_file);
        drop(workbook);
        Ok(PreparedFileOutput {
            target_path: self.target_path.clone(),
            temp_path: self.temp_path.take(),
        })
    }
}
