//! Quote-aware, source-bounded CSV chunk reader for streaming execution.

use polars_io::SerReader;

type ExecError = super::ExecutorError;
type ExecOptions = super::ExecutionOptions;
type Frame = polars::prelude::DataFrame;

/// Bytes read from a CSV source per refill (4 MiB).
pub(super) const CSV_SOURCE_READ_BLOCK_BYTES: usize = 4_194_304;
/// Records that pin Polars' inferred schema (the eager inference window).
pub(super) const CSV_SOURCE_SCHEMA_SAMPLE_RECORDS: usize = 100;
/// csv-core scratch for field bytes (64 KiB).
const CSV_SOURCE_FIELD_SCRATCH_BYTES: usize = 65_536;
/// csv-core scratch for field end offsets.
const CSV_SOURCE_FIELD_END_SLOTS: usize = 1024;

pub(super) struct CsvSourceParams {
    pub(super) has_header: bool,
    pub(super) separator: u8,
    pub(super) chunk_rows: usize,
}

struct ScanRange {
    start_byte_index: usize,
    max_records_count: usize,
}

/// One CSV source handle for the whole run. `csv-core` finds quote-aware record
/// boundaries without allocating per record, and each chunk's raw bytes go
/// straight to Polars.
pub(super) struct SourceBoundedCsvSource<R: std::io::Read> {
    input: R,
    boundaries: csv_core::Reader,
    buffer: Vec<u8>,
    field_scratch: Vec<u8>,
    end_scratch: Vec<usize>,
    separator: u8,
    chunk_rows: usize,
    schema: polars::prelude::SchemaRef,
    has_header: bool,
    is_input_finished: bool,
    is_finished: bool,
    has_emitted_empty: bool,
    is_header_only: bool,
}

impl SourceBoundedCsvSource<std::fs::File> {
    pub(super) fn new(
        pipeline: &crate::schema::Pipeline,
        options: &ExecOptions,
    ) -> Result<Self, ExecError> {
        let input_path = pipeline.io.input_files().first().ok_or_else(|| {
            ExecError::Configuration(
                "source-bounded streaming requires exactly one file input".to_string(),
            )
        })?;
        debug_assert_ne!(input_path, "");
        let default_policy;
        let policy = if let Some(policy) = options.input_load_policy.as_ref() {
            policy
        } else {
            default_policy =
                super::data_loading::FileLoadPolicy::for_input_files(pipeline.io.input_files());
            &default_policy
        };
        let path = super::data_loading::validate_input_path(input_path, policy)?;
        let label = super::data_loading::input_file_label(&path);
        let file = std::fs::File::open(&path)
            .map_err(|error| ExecError::IoError(format!("Failed to open CSV source: {error}")))?;
        let separator = super::data_loading::pipeline_csv_delimiter(&pipeline.io.delimiter)?;
        let params = CsvSourceParams {
            has_header: pipeline.io.has_header,
            separator,
            chunk_rows: super::source_bounded_chunk_size(options)?,
        };
        let source = Self::from_reader(file, params)
            .map_err(|error| super::data_loading::name_csv_input(error, &label))?;
        if source.is_header_only {
            super::data_loading::warn_header_only_csv(&label);
        }
        super::data_loading::warn_duplicated_raw_csv_headers(
            &label,
            &path,
            &super::data_loading::DataLoadConfig {
                format: super::data_loading::DataFormat::Csv,
                has_header: pipeline.io.has_header,
                csv_delimiter: separator,
                excel_sheet_name: None,
                json_row_pointer: None,
                json_column_paths: None,
                xml_row_path: None,
                xml_column_paths: None,
            },
        );
        super::data_loading::warn_blank_csv_records(&path);
        debug_assert_ne!(source.chunk_rows, 0);
        Ok(source)
    }
}

impl<R: std::io::Read> SourceBoundedCsvSource<R> {
    pub(super) fn from_reader(input: R, params: CsvSourceParams) -> Result<Self, ExecError> {
        if params.chunk_rows == 0 {
            return Err(ExecError::Configuration(
                "CSV chunk size must be positive".to_string(),
            ));
        }
        debug_assert_ne!(params.chunk_rows, 0);
        let mut source = Self {
            input,
            boundaries: csv_core::ReaderBuilder::new()
                .delimiter(params.separator)
                .build(),
            buffer: Vec::new(),
            field_scratch: vec![0; CSV_SOURCE_FIELD_SCRATCH_BYTES],
            end_scratch: vec![0; CSV_SOURCE_FIELD_END_SLOTS],
            separator: params.separator,
            chunk_rows: params.chunk_rows,
            schema: std::sync::Arc::new(polars::prelude::Schema::with_capacity(0)),
            has_header: params.has_header,
            is_input_finished: false,
            is_finished: false,
            has_emitted_empty: false,
            is_header_only: false,
        };
        let (header_end, header_records) = source.scan_records(ScanRange {
            start_byte_index: 0,
            max_records_count: usize::from(params.has_header),
        })?;
        let (sample_end, sample_records) = source.scan_records(ScanRange {
            start_byte_index: header_end,
            max_records_count: CSV_SOURCE_SCHEMA_SAMPLE_RECORDS,
        })?;
        source.is_header_only = header_records > 0 && sample_records == 0;
        super::data_loading::reject_unsupported_csv_prefix(&source.buffer)?;
        if header_records == 0 && sample_records == 0 {
            return Err(ExecError::DataLoading(
                "CSV source has no header or data".to_string(),
            ));
        }
        let sample_df = super::ragged::infer_sample_schema(
            &source.buffer[..sample_end],
            &source.buffer[..header_end],
            &params,
        )?;
        source.schema = sample_df.schema().clone();
        source.buffer.drain(..header_end);
        debug_assert!(sample_end >= header_end);
        Ok(source)
    }

    pub(super) fn next_chunk(&mut self) -> Result<Option<Frame>, ExecError> {
        if self.is_finished {
            return Ok(None);
        }
        let (chunk_end, records_count) = self.scan_records(ScanRange {
            start_byte_index: 0,
            max_records_count: self.chunk_rows,
        })?;
        if records_count == 0 {
            self.is_finished = true;
            if self.has_header && !self.has_emitted_empty {
                self.has_emitted_empty = true;
                return Ok(Some(Frame::empty_with_schema(&self.schema)));
            }
            return Ok(None);
        }
        self.has_emitted_empty = true;
        let mut options =
            super::data_loading::csv_read_options_with_delimiter(false, self.separator);
        options.raise_if_empty = false;
        options.schema = Some(self.schema.clone());
        let chunk = options
            .into_reader_with_file_handle(std::io::Cursor::new(&self.buffer[..chunk_end]))
            .finish()
            .map_err(|error| super::ragged::csv_chunk_error(&error, self.separator))?;
        self.buffer.drain(..chunk_end);
        debug_assert!(records_count <= self.chunk_rows);
        Ok(Some(chunk))
    }

    fn scan_records(&mut self, range: ScanRange) -> Result<(usize, usize), ExecError> {
        debug_assert!(range.start_byte_index <= self.buffer.len());
        self.boundaries.reset();
        let mut byte_pos = range.start_byte_index;
        let mut record_end = range.start_byte_index;
        let mut records_count: usize = 0;
        while records_count < range.max_records_count {
            if byte_pos == self.buffer.len() && !self.is_input_finished {
                self.fill_block()?;
                continue;
            }
            let (result, consumed, _, _) = self.boundaries.read_record(
                &self.buffer[byte_pos..],
                &mut self.field_scratch,
                &mut self.end_scratch,
            );
            byte_pos = byte_pos.saturating_add(consumed);
            match result {
                csv_core::ReadRecordResult::Record => {
                    records_count = records_count.saturating_add(1);
                    byte_pos = self.consume_crlf_tail(byte_pos)?;
                    record_end = byte_pos;
                }
                csv_core::ReadRecordResult::End => break,
                csv_core::ReadRecordResult::InputEmpty
                | csv_core::ReadRecordResult::OutputFull
                | csv_core::ReadRecordResult::OutputEndsFull => {}
            }
        }
        debug_assert!(record_end <= self.buffer.len());
        Ok((record_end, records_count))
    }

    fn consume_crlf_tail(&mut self, byte_pos: usize) -> Result<usize, ExecError> {
        debug_assert!(byte_pos <= self.buffer.len());
        let Some(prev_idx) = byte_pos.checked_sub(1) else {
            return Ok(byte_pos);
        };
        if self.buffer[prev_idx] != b'\r' {
            return Ok(byte_pos);
        }
        if byte_pos == self.buffer.len() && !self.is_input_finished {
            self.fill_block()?;
        }
        if self.buffer.get(byte_pos) == Some(&b'\n') {
            return Ok(byte_pos.saturating_add(1));
        }
        Ok(byte_pos)
    }

    fn fill_block(&mut self) -> Result<(), ExecError> {
        let filled_before = self.buffer.len();
        let target_len = filled_before.saturating_add(CSV_SOURCE_READ_BLOCK_BYTES);
        self.buffer.resize(target_len, 0);
        let mut filled = filled_before;
        while filled < self.buffer.len() {
            match self.input.read(&mut self.buffer[filled..]) {
                Ok(0) => {
                    self.is_input_finished = true;
                    break;
                }
                Ok(count) => filled = filled.saturating_add(count),
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) => {
                    self.buffer.truncate(filled);
                    return Err(ExecError::DataLoading(format!(
                        "Failed to read CSV source: {error}"
                    )));
                }
            }
        }
        self.buffer.truncate(filled);
        debug_assert!(self.buffer.len() >= filled_before);
        Ok(())
    }
}
