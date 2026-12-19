use super::StreamingProgress;
use crate::executor::data_loading::{DataFormat, DataLoadConfig};
use crate::executor::planner::StreamingChunkEstimate;
use crate::executor::ExecutorError;
use polars::prelude::*;
use polars_io::prelude::{CsvEncoding, CsvParseOptions};
use seaglass_data_io::file_formats::ensure_tabular_path_supported;
use seaglass_data_io::json::read_json_to_dataframe;
use seaglass_data_io::xml::read_generated_xml_to_dataframe;
use seaglass_dataframe_model::polars_engine::InMemoryCollect;
use std::num::NonZeroUsize;
use std::sync::Arc;

const ESTIMATED_ROW_BYTES: u64 = 100;
const JSON_ESTIMATED_ROW_BYTES: u64 = 200;
const XML_ESTIMATED_ROW_BYTES: u64 = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamingChunkEstimateRequest {
    pub total_row_count: usize,
    pub chunk_row_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamingByteEstimateRequest<'a> {
    pub byte_count: u64,
    pub estimated_row_bytes: u64,
    pub chunk_row_count: usize,
    pub source_name: &'a str,
}

fn csv_parse_options() -> CsvParseOptions {
    CsvParseOptions {
        separator: b',',
        quote_char: Some(b'"'),
        eol_char: b'\n',
        encoding: CsvEncoding::Utf8,
        null_values: None,
        missing_is_null: true,
        truncate_ragged_lines: false,
        comment_prefix: None,
        try_parse_dates: false,
        decimal_comma: false,
    }
}

fn csv_read_options(has_header: bool) -> CsvReadOptions {
    CsvReadOptions {
        path: None,
        rechunk: false,
        n_threads: None,
        low_memory: false,
        n_rows: None,
        row_index: None,
        columns: None,
        projection: None,
        schema: None,
        schema_overwrite: None,
        column_names_overwrite: None,
        dtype_overwrite: None,
        parse_options: Arc::new(csv_parse_options()),
        has_header,
        chunk_size: 1 << 18,
        skip_rows: 0,
        skip_lines: 0,
        skip_rows_after_header: 0,
        infer_schema_length: Some(100),
        infer_schema_files: NonZeroUsize::MAX,
        raise_if_empty: true,
        ignore_errors: false,
        fields_to_cast: Vec::new(),
    }
}

pub fn estimate_streaming_chunks_from_rows(
    request: StreamingChunkEstimateRequest,
) -> StreamingChunkEstimate {
    match streaming_chunk_count(request) {
        Some(chunks) => StreamingChunkEstimate::Known { chunks },
        None => StreamingChunkEstimate::Unknown {
            reason: "streaming chunk size must be greater than zero".to_string(),
        },
    }
}

pub fn estimate_streaming_chunks_from_bytes(
    request: StreamingByteEstimateRequest<'_>,
) -> StreamingChunkEstimate {
    let estimated_rows = match std::num::NonZeroU64::new(request.estimated_row_bytes) {
        Some(row_bytes) => request.byte_count.div_ceil(row_bytes.get()),
        None => {
            return StreamingChunkEstimate::Unknown {
                reason: format!(
                    "{} estimated row bytes must be greater than zero",
                    request.source_name
                ),
            };
        }
    };

    let total_row_count = match usize::try_from(estimated_rows) {
        Ok(rows) => rows,
        Err(error) => {
            return StreamingChunkEstimate::Unknown {
                reason: format!(
                    "{} estimated row count exceeds usize: {error}",
                    request.source_name
                ),
            };
        }
    };

    estimate_streaming_chunks_from_rows(StreamingChunkEstimateRequest {
        total_row_count,
        chunk_row_count: request.chunk_row_count,
    })
}

fn streaming_chunk_count(input: StreamingChunkEstimateRequest) -> Option<usize> {
    let chunk_rows = NonZeroUsize::new(input.chunk_row_count)?;
    Some(input.total_row_count.div_ceil(chunk_rows.get()))
}
/// Trait for streaming data sources
pub trait StreamingDataSource {
    /// Create a lazy frame for streaming processing
    fn scan_lazy(&self) -> Result<LazyFrame, ExecutorError>;

    /// Get estimated number of chunks or a structured unknown reason.
    fn estimated_chunks(&self, chunk_size: usize) -> StreamingChunkEstimate;
}

fn observe_source(
    port: &dyn super::io::SourcePort,
    path: &str,
) -> Result<super::io::SourceObservation, ExecutorError> {
    port.observe(&super::io::SourceRequest {
        location: path.to_string(),
        max_bytes: super::io::DEFAULT_SOURCE_LIMIT_BYTES,
    })
    .map_err(|error| ExecutorError::IoError(error.to_string()))
}

/// CSV streaming data source
pub struct CsvStreamingSource {
    path: String,
    has_header: bool,
    delimiter: u8,
    source_port: Arc<dyn super::io::SourcePort>,
}

impl CsvStreamingSource {
    pub fn new(path: impl Into<String>, config: &DataLoadConfig) -> Self {
        Self::with_port(path, config, super::io::platform_source())
    }

    pub fn with_port(
        path: impl Into<String>,
        config: &DataLoadConfig,
        source_port: Arc<dyn super::io::SourcePort>,
    ) -> Self {
        Self {
            path: path.into(),
            has_header: config.has_header,
            delimiter: config.csv_delimiter,
            source_port,
        }
    }

    pub fn with_delimiter(mut self, delimiter: u8) -> Self {
        self.delimiter = delimiter;
        self
    }
}

impl StreamingDataSource for CsvStreamingSource {
    fn scan_lazy(&self) -> Result<LazyFrame, ExecutorError> {
        // Eagerly read the CSV then wrap as lazy.
        // Using LazyCsvReader + .collect() requires the polars `new_streaming`
        // feature which has known issues (polars #22231). Loading eagerly and
        // converting to lazy lets the chunk iterator's .slice().collect() work
        // on in-memory data without that feature.
        crate::executor::data_loading::reject_text_format_read_as_csv(
            &crate::executor::data_loading::DataFormat::Csv,
            &self.path,
        )?;
        let observation = observe_source(self.source_port.as_ref(), &self.path)?;
        crate::executor::data_loading::reject_unsupported_csv_prefix_in(
            &observation.bytes,
            &crate::executor::data_loading::input_file_label(std::path::Path::new(&self.path)),
        )?;
        let source = std::io::Cursor::new(observation.bytes.to_vec());

        let read_opts = csv_read_options(self.has_header)
            .with_parse_options(csv_parse_options().with_separator(self.delimiter));

        let df = crate::executor::data_loading::read_csv_with_sampled_types(read_opts, source)
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to read CSV: {e}")))?;
        // A header-only file samples no values, so every column is text here too; the same
        // dtype failures otherwise appear without the file that caused them.
        if df.height() == 0 && df.width() > 0 {
            crate::executor::data_loading::warn_header_only_csv(
                &crate::executor::data_loading::input_file_label(std::path::Path::new(&self.path)),
            );
        }

        Ok(df.lazy())
    }

    fn estimated_chunks(&self, chunk_size: usize) -> StreamingChunkEstimate {
        let observation = match observe_source(self.source_port.as_ref(), &self.path) {
            Ok(observation) => observation,
            Err(error) => {
                return StreamingChunkEstimate::Unknown {
                    reason: format!("csv metadata unavailable: {error}"),
                };
            }
        };
        estimate_streaming_chunks_from_bytes(StreamingByteEstimateRequest {
            byte_count: observation.byte_count,
            estimated_row_bytes: ESTIMATED_ROW_BYTES,
            chunk_row_count: chunk_size,
            source_name: "csv",
        })
    }
}

/// Parquet streaming data source
pub struct ParquetStreamingSource {
    path: String,
    columns: Option<Vec<String>>,
    row_count: Option<u32>,
    source_port: Arc<dyn super::io::SourcePort>,
}

impl ParquetStreamingSource {
    pub fn new(path: impl Into<String>) -> Self {
        Self::with_port(path, super::io::platform_source())
    }

    pub fn with_port(path: impl Into<String>, source_port: Arc<dyn super::io::SourcePort>) -> Self {
        Self {
            path: path.into(),
            columns: None,
            row_count: None,
            source_port,
        }
    }

    pub fn with_columns(mut self, columns: Vec<String>) -> Self {
        self.columns = Some(columns);
        self
    }

    pub fn with_row_count(mut self, row_count: u32) -> Self {
        self.row_count = Some(row_count);
        self
    }
}

impl StreamingDataSource for ParquetStreamingSource {
    fn scan_lazy(&self) -> Result<LazyFrame, ExecutorError> {
        // Load parquet file and convert to LazyFrame
        // NOTE: This is not true streaming for Parquet, but Polars doesn't expose scan_parquet in our version
        let observation = observe_source(self.source_port.as_ref(), &self.path)?;
        let source = std::io::Cursor::new(observation.bytes.to_vec());

        let dataframe = ParquetReader::new(source)
            .finish()
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to read Parquet: {e}")))?;

        Ok(dataframe.lazy())
    }

    fn estimated_chunks(&self, chunk_size: usize) -> StreamingChunkEstimate {
        let observation = match observe_source(self.source_port.as_ref(), &self.path) {
            Ok(observation) => observation,
            Err(error) => {
                return StreamingChunkEstimate::Unknown {
                    reason: format!("parquet metadata unavailable: {error}"),
                };
            }
        };
        let source = std::io::Cursor::new(observation.bytes.to_vec());

        match ParquetReader::new(source)
            .with_projection(Some(vec![0])) // Just read first column for metadata
            .finish()
        {
            Ok(df) => estimate_streaming_chunks_from_rows(StreamingChunkEstimateRequest {
                total_row_count: df.height(),
                chunk_row_count: chunk_size,
            }),
            Err(error) => StreamingChunkEstimate::Unknown {
                reason: format!("parquet row-count estimate unavailable: {error}"),
            },
        }
    }
}

/// JSON streaming data source.
pub struct JsonStreamingSource {
    path: String,
    source_port: Arc<dyn super::io::SourcePort>,
}

impl JsonStreamingSource {
    pub fn new(path: impl Into<String>) -> Self {
        Self::with_port(path, super::io::platform_source())
    }

    pub fn with_port(path: impl Into<String>, source_port: Arc<dyn super::io::SourcePort>) -> Self {
        Self {
            path: path.into(),
            source_port,
        }
    }
}

impl StreamingDataSource for JsonStreamingSource {
    fn scan_lazy(&self) -> Result<LazyFrame, ExecutorError> {
        // Polars does not expose lazy JSON scanning here, so mirror CSV/Parquet:
        // load the bounded JSON source through the shared parser, then slice the
        // in-memory LazyFrame in ChunkedDataIterator.
        let observation = observe_source(self.source_port.as_ref(), &self.path)?;
        let dataframe = read_json_to_dataframe(&observation.bytes)
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to read JSON: {e}")))?;
        Ok(dataframe.lazy())
    }

    fn estimated_chunks(&self, chunk_size: usize) -> StreamingChunkEstimate {
        let observation = match observe_source(self.source_port.as_ref(), &self.path) {
            Ok(observation) => observation,
            Err(error) => {
                return StreamingChunkEstimate::Unknown {
                    reason: format!("json metadata unavailable: {error}"),
                };
            }
        };
        estimate_streaming_chunks_from_bytes(StreamingByteEstimateRequest {
            byte_count: observation.byte_count,
            estimated_row_bytes: JSON_ESTIMATED_ROW_BYTES,
            chunk_row_count: chunk_size,
            source_name: "json",
        })
    }
}

/// Generated-shape XML streaming data source.
pub struct XmlStreamingSource {
    path: String,
    source_port: Arc<dyn super::io::SourcePort>,
}

impl XmlStreamingSource {
    pub fn new(path: impl Into<String>) -> Self {
        Self::with_port(path, super::io::platform_source())
    }

    pub fn with_port(path: impl Into<String>, source_port: Arc<dyn super::io::SourcePort>) -> Self {
        Self {
            path: path.into(),
            source_port,
        }
    }
}

impl StreamingDataSource for XmlStreamingSource {
    fn scan_lazy(&self) -> Result<LazyFrame, ExecutorError> {
        let observation = observe_source(self.source_port.as_ref(), &self.path)?;
        let content = std::str::from_utf8(&observation.bytes).map_err(|error| {
            ExecutorError::DataLoading(format!("Failed to decode XML: {error}"))
        })?;
        let dataframe = read_generated_xml_to_dataframe(content).map_err(|e| {
            ExecutorError::DataLoading(format!("Failed to read generated XML: {e}"))
        })?;
        Ok(dataframe.lazy())
    }

    fn estimated_chunks(&self, chunk_size: usize) -> StreamingChunkEstimate {
        let observation = match observe_source(self.source_port.as_ref(), &self.path) {
            Ok(observation) => observation,
            Err(error) => {
                return StreamingChunkEstimate::Unknown {
                    reason: format!("xml metadata unavailable: {error}"),
                };
            }
        };
        estimate_streaming_chunks_from_bytes(StreamingByteEstimateRequest {
            byte_count: observation.byte_count,
            estimated_row_bytes: XML_ESTIMATED_ROW_BYTES,
            chunk_row_count: chunk_size,
            source_name: "xml",
        })
    }
}

/// Factory for creating streaming data sources
pub struct StreamingSourceFactory;

impl StreamingSourceFactory {
    /// Compatibility shell that selects the current platform adapter.
    pub fn create_source(
        file_path: &str,
        config: &DataLoadConfig,
    ) -> Result<Box<dyn StreamingDataSource>, ExecutorError> {
        Self::create_source_with_port(file_path, config, super::io::platform_source())
    }

    /// r[impl pipeline-execution.streaming-io-port-boundary.composition]
    /// Reusable composition entrypoint with an explicit source capability.
    pub fn create_source_with_port(
        file_path: &str,
        config: &DataLoadConfig,
        source_port: Arc<dyn super::io::SourcePort>,
    ) -> Result<Box<dyn StreamingDataSource>, ExecutorError> {
        ensure_tabular_path_supported(file_path)
            .map_err(|error| ExecutorError::UnsupportedFormat(error.to_string()))?;
        let format = DataFormat::from_extension(file_path).ok_or_else(|| {
            let lower_path = file_path.to_ascii_lowercase();
            if lower_path.ends_with(".yaml") || lower_path.ends_with(".yml") || lower_path.ends_with(".toml") {
                ExecutorError::UnsupportedFormat("format is not part of the CSV/Parquet/Excel/JSON/generated XML tabular source/sink matrix".to_string())
            } else {
                ExecutorError::UnsupportedFormat("Unknown file extension".to_string())
            }
        })?;

        if config.json_row_pointer.is_some()
            || config.json_column_paths.is_some()
            || config.xml_row_path.is_some()
            || config.xml_column_paths.is_some()
        {
            return Err(ExecutorError::UnsupportedFeature(
                "explicit JSON/XML source selectors require bounded in-memory execution".into(),
            ));
        }

        match format {
            DataFormat::Csv => Ok(Box::new(CsvStreamingSource::with_port(
                file_path,
                config,
                source_port,
            ))),
            DataFormat::Parquet => Ok(Box::new(ParquetStreamingSource::with_port(
                file_path,
                source_port,
            ))),
            DataFormat::Json => Ok(Box::new(JsonStreamingSource::with_port(
                file_path,
                source_port,
            ))),
            DataFormat::Xml => Ok(Box::new(XmlStreamingSource::with_port(
                file_path,
                source_port,
            ))),
            DataFormat::Excel => Err(ExecutorError::UnsupportedFormat(
                "Excel files don't support streaming. Convert to CSV or Parquet first.".to_string(),
            )),
            DataFormat::Arrow => Err(ExecutorError::UnsupportedFormat(
                "Arrow IPC files don't support streaming. Convert to Parquet first, or read without streaming.".to_string(),
            )),
        }
    }
}

/// Iterator for processing data in chunks
///
/// Progress uses one-based chunk counts, including a partial final chunk.
pub struct ChunkedDataIterator {
    lazy_frame: LazyFrame,
    chunk_size: usize,
    offset: usize,
    #[allow(dead_code)] // Reserved for progress tracking with known total
    total_rows: Option<usize>,
    progress: Box<dyn StreamingProgress>,
}

impl ChunkedDataIterator {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::usize_in_public_api,
            reason = "chunk iterator offsets and sizes use usize internally"
        )
    )]
    pub fn new(
        lazy_frame: LazyFrame,
        chunk_size: usize,
        progress: Box<dyn StreamingProgress>,
    ) -> Self {
        Self {
            lazy_frame,
            chunk_size,
            offset: 0,
            total_rows: None,
            progress,
        }
    }

    /// Process the next chunk
    pub fn next_chunk(&mut self) -> Result<Option<DataFrame>, ExecutorError> {
        let chunk_row_count = self.validated_chunk_size()?;
        let chunk_start_index = i64::try_from(self.offset).map_err(|_| {
            ExecutorError::Configuration("streaming offset exceeds i64 range".to_string())
        })?;
        let chunk_query = self
            .lazy_frame
            .clone()
            .slice(chunk_start_index, chunk_row_count);

        match chunk_query.collect_in_memory() {
            Ok(df) => {
                if df.height() == 0 {
                    return Ok(None);
                }

                self.offset = self.offset.saturating_add(df.height());
                let chunk_number = streaming_chunk_count(StreamingChunkEstimateRequest {
                    total_row_count: self.offset,
                    chunk_row_count: self.chunk_size,
                })
                .ok_or_else(|| {
                    ExecutorError::Configuration(
                        "streaming chunk size must be greater than zero".to_string(),
                    )
                })?;
                self.progress.on_chunk_processed(chunk_number, self.offset);

                Ok(Some(df))
            }
            Err(e) => {
                let error_msg = format!("Failed to collect chunk: {e}");
                self.progress.on_streaming_error(&error_msg);
                Err(ExecutorError::DataLoading(error_msg))
            }
        }
    }

    fn validated_chunk_size(&self) -> Result<u32, ExecutorError> {
        if self.chunk_size == 0 {
            return Err(ExecutorError::Configuration(
                "streaming chunk size must be greater than zero".to_string(),
            ));
        }

        u32::try_from(self.chunk_size).map_err(|_| {
            ExecutorError::Configuration("streaming chunk size exceeds u32 range".to_string())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ESTIMATE_ROW_COUNT: usize = 25;
    const ESTIMATE_CHUNK_ROW_COUNT: usize = 10;
    const BYTE_ESTIMATE_BYTES: u64 = 2_000;
    const BYTE_ESTIMATE_ROW_BYTES: u64 = 100;
    const ZERO_CHUNK_ROW_COUNT: usize = 0;
    const ZERO_ROW_BYTES: u64 = 0;
    const FAKE_JSON_ROWS: usize = 1;

    #[derive(Debug)]
    struct FakeSourcePort {
        result: Result<super::super::io::SourceObservation, super::super::io::SourceError>,
    }

    impl super::super::io::SourcePort for FakeSourcePort {
        fn observe(
            &self,
            _request: &super::super::io::SourceRequest,
        ) -> Result<super::super::io::SourceObservation, super::super::io::SourceError> {
            self.result.clone()
        }
    }

    struct RecordingProgress {
        chunks: Arc<std::sync::Mutex<Vec<(usize, usize)>>>,
    }

    impl StreamingProgress for RecordingProgress {
        fn on_chunk_processed(&self, chunk_number: usize, total_rows: usize) {
            self.chunks
                .lock()
                .expect("progress recorder lock")
                .push((chunk_number, total_rows));
        }

        fn on_streaming_start(&self, _estimated_chunks: Option<usize>) {}

        fn on_streaming_complete(&self, _total_rows: usize, _duration_ms: u64) {}

        fn on_streaming_error(&self, error: &str) {
            panic!("unexpected streaming error: {error}");
        }
    }

    #[test]
    fn chunk_progress_counts_partial_chunks_and_stops_at_end_of_input() {
        let cases: &[(i64, &[(usize, usize)])] = &[
            (0, &[]),
            (5, &[(1, 5)]),
            (20, &[(1, 10), (2, 20)]),
            (25, &[(1, 10), (2, 20), (3, 25)]),
        ];
        for &(row_count, expected_progress) in cases {
            let expected_ids: Vec<i64> = (0..row_count).collect();
            let frame = df!["id" => &expected_ids].expect("input frame");
            let progress = Arc::new(std::sync::Mutex::new(Vec::new()));
            let mut iterator = ChunkedDataIterator::new(
                frame.lazy(),
                10,
                Box::new(RecordingProgress {
                    chunks: progress.clone(),
                }),
            );
            let mut actual_ids = Vec::new();
            while let Some(chunk) = iterator.next_chunk().expect("next chunk") {
                actual_ids.extend(
                    chunk
                        .column("id")
                        .expect("id column")
                        .i64()
                        .expect("integer ids")
                        .into_no_null_iter(),
                );
            }
            assert_eq!(actual_ids, expected_ids);
            assert!(iterator.next_chunk().expect("already exhausted").is_none());
            assert_eq!(
                progress.lock().expect("callback events").as_slice(),
                expected_progress,
                "row count: {row_count}",
            );
        }
    }

    #[test]
    fn json_source_uses_supplied_port_without_path_io() {
        let bytes = std::sync::Arc::<[u8]>::from(&br#"[{"value":1}]"#[..]);
        let source = JsonStreamingSource::with_port(
            "not-a-real-path",
            Arc::new(FakeSourcePort {
                result: Ok(super::super::io::SourceObservation {
                    byte_count: u64::try_from(bytes.len()).expect("fixture size fits u64"),
                    bytes,
                }),
            }),
        );

        let dataframe = source
            .scan_lazy()
            .expect("fake source should scan")
            .collect()
            .expect("fake source should collect");
        assert_eq!(dataframe.height(), FAKE_JSON_ROWS);
    }

    #[test]
    fn csv_source_uses_configured_delimiter_through_supplied_port() {
        let bytes = Arc::<[u8]>::from(&b"name;age\nalice;30\nbob;40\n"[..]);
        let config = DataLoadConfig {
            format: DataFormat::Csv,
            has_header: true,
            csv_delimiter: b';',
            excel_sheet_name: None,
            json_row_pointer: None,
            json_column_paths: None,
            xml_row_path: None,
            xml_column_paths: None,
        };
        let source = CsvStreamingSource::with_port(
            "not-a-real-path",
            &config,
            Arc::new(FakeSourcePort {
                result: Ok(super::super::io::SourceObservation {
                    byte_count: u64::try_from(bytes.len()).expect("fixture size fits u64"),
                    bytes,
                }),
            }),
        );
        let frame = source
            .scan_lazy()
            .expect("fake source should scan")
            .collect()
            .expect("fake source should collect");
        assert_eq!(frame.get_column_names(), ["name", "age"]);
        assert_eq!(frame.height(), 2);
    }

    #[test]
    fn csv_source_refuses_utf16_bytes_from_supplied_port() {
        let mut wide = vec![0xFF, 0xFE];
        for unit in "name,age\nalice,30\n".encode_utf16() {
            wide.extend(unit.to_le_bytes());
        }
        let bytes = Arc::<[u8]>::from(wide);
        let config = DataLoadConfig {
            format: DataFormat::Csv,
            has_header: true,
            csv_delimiter: b',',
            excel_sheet_name: None,
            json_row_pointer: None,
            json_column_paths: None,
            xml_row_path: None,
            xml_column_paths: None,
        };
        let source = CsvStreamingSource::with_port(
            "not-a-real-path",
            &config,
            Arc::new(FakeSourcePort {
                result: Ok(super::super::io::SourceObservation {
                    byte_count: u64::try_from(bytes.len()).expect("fixture size fits u64"),
                    bytes,
                }),
            }),
        );

        let Err(error) = source.scan_lazy() else {
            panic!("a UTF-16 stream must be refused");
        };

        assert!(error.to_string().contains("UTF-16"), "{error}");
    }

    #[test]
    fn csv_source_widens_columns_after_the_type_sample() {
        let rows: Vec<String> = (0..150).map(|row| row.to_string()).collect();
        let csv = format!("reading\n{}\nn/a\n", rows.join("\n"));
        let bytes = Arc::<[u8]>::from(csv.into_bytes());
        let config = DataLoadConfig {
            format: DataFormat::Csv,
            has_header: true,
            csv_delimiter: b',',
            excel_sheet_name: None,
            json_row_pointer: None,
            json_column_paths: None,
            xml_row_path: None,
            xml_column_paths: None,
        };
        let source = CsvStreamingSource::with_port(
            "not-a-real-path",
            &config,
            Arc::new(FakeSourcePort {
                result: Ok(super::super::io::SourceObservation {
                    byte_count: u64::try_from(bytes.len()).expect("fixture size fits u64"),
                    bytes,
                }),
            }),
        );

        let frame = source
            .scan_lazy()
            .expect("a late text value widens its column")
            .collect()
            .expect("widened source should collect");

        assert_eq!(frame.height(), 151);
        assert_eq!(
            frame.column("reading").expect("reading column").dtype(),
            &polars::prelude::DataType::String
        );
    }

    #[test]
    fn csv_source_keeps_zero_padded_identifiers_as_text() {
        let bytes = Arc::<[u8]>::from(&b"zip\n01234\n90210\n"[..]);
        let config = DataLoadConfig {
            format: DataFormat::Csv,
            has_header: true,
            csv_delimiter: b',',
            excel_sheet_name: None,
            json_row_pointer: None,
            json_column_paths: None,
            xml_row_path: None,
            xml_column_paths: None,
        };
        let source = CsvStreamingSource::with_port(
            "not-a-real-path",
            &config,
            Arc::new(FakeSourcePort {
                result: Ok(super::super::io::SourceObservation {
                    byte_count: u64::try_from(bytes.len()).expect("fixture size fits u64"),
                    bytes,
                }),
            }),
        );

        let frame = source
            .scan_lazy()
            .expect("zero-padded source should scan")
            .collect()
            .expect("zero-padded source should collect");

        let zip = frame.column("zip").expect("zip column");
        assert_eq!(zip.dtype(), &polars::prelude::DataType::String);
        assert_eq!(zip.str().expect("text column").get(0), Some("01234"));
    }

    #[test]
    fn json_source_preserves_supplied_port_failure() {
        let source = JsonStreamingSource::with_port(
            "denied",
            Arc::new(FakeSourcePort {
                result: Err(super::super::io::SourceError::Denied {
                    location: "denied".to_string(),
                }),
            }),
        );

        assert!(matches!(source.scan_lazy(), Err(ExecutorError::IoError(_))));
    }

    #[test]
    fn row_chunk_estimates_cover_empty_exact_partial_and_maximum_counts() {
        for (rows, chunk_size, expected) in [
            (0, 10, 0),
            (5, 10, 1),
            (20, 10, 2),
            (25, 10, 3),
            (usize::MAX, 1, usize::MAX),
            (usize::MAX, 2, usize::MAX / 2 + 1),
            (usize::MAX, usize::MAX, 1),
        ] {
            let estimate = estimate_streaming_chunks_from_rows(StreamingChunkEstimateRequest {
                total_row_count: rows,
                chunk_row_count: chunk_size,
            });
            assert_eq!(
                estimate,
                StreamingChunkEstimate::Known { chunks: expected },
                "rows: {rows}, chunk size: {chunk_size}",
            );
        }
    }

    #[test]
    fn zero_estimate_divisors_return_unknown() {
        let row_estimate = estimate_streaming_chunks_from_rows(StreamingChunkEstimateRequest {
            total_row_count: ESTIMATE_ROW_COUNT,
            chunk_row_count: ZERO_CHUNK_ROW_COUNT,
        });
        assert!(matches!(
            row_estimate,
            StreamingChunkEstimate::Unknown { .. }
        ));

        for (row_bytes, chunk_rows) in [
            (ZERO_ROW_BYTES, ESTIMATE_CHUNK_ROW_COUNT),
            (BYTE_ESTIMATE_ROW_BYTES, ZERO_CHUNK_ROW_COUNT),
        ] {
            let byte_estimate =
                estimate_streaming_chunks_from_bytes(StreamingByteEstimateRequest {
                    byte_count: BYTE_ESTIMATE_BYTES,
                    estimated_row_bytes: row_bytes,
                    chunk_row_count: chunk_rows,
                    source_name: "test",
                });
            assert!(matches!(
                byte_estimate,
                StreamingChunkEstimate::Unknown { .. }
            ));
        }
    }

    #[test]
    fn byte_chunk_estimates_round_up_without_inventing_empty_chunks() {
        for (bytes, expected) in [(0, 0), (1, 1), (1_000, 1), (1_001, 2)] {
            let estimate = estimate_streaming_chunks_from_bytes(StreamingByteEstimateRequest {
                byte_count: bytes,
                estimated_row_bytes: BYTE_ESTIMATE_ROW_BYTES,
                chunk_row_count: ESTIMATE_CHUNK_ROW_COUNT,
                source_name: "test",
            });
            assert_eq!(
                estimate,
                StreamingChunkEstimate::Known { chunks: expected },
                "bytes: {bytes}",
            );
        }
    }

    fn test_temp_file(file_name: &str, suffix: &str, content: &str) -> tempfile::NamedTempFile {
        let scratch_root = std::path::Path::new("target/tmp");
        std::fs::create_dir_all(scratch_root).expect("create streaming source scratch directory");
        let file = tempfile::Builder::new()
            .prefix(file_name)
            .suffix(suffix)
            .tempfile_in(scratch_root)
            .expect("create temp file");
        std::fs::write(file.path(), content).expect("write temp file");
        file
    }

    fn test_temp_json_file(file_name: &str, content: &str) -> tempfile::NamedTempFile {
        test_temp_file(file_name, ".json", content)
    }

    #[test]
    fn preserves_streaming_source_rejects_before_source_construction_or_io() {
        let config = DataLoadConfig {
            format: DataFormat::Csv,
            has_header: true,
            csv_delimiter: b',',
            excel_sheet_name: None,
            json_row_pointer: None,
            json_column_paths: None,
            xml_row_path: None,
            xml_column_paths: None,
        };

        for path in ["missing-stream.pr", "missing-stream.prb"] {
            let error = match StreamingSourceFactory::create_source(path, &config) {
                Ok(_) => panic!("Preserves streaming source must fail closed"),
                Err(error) => error,
            };
            assert!(matches!(
                error,
                ExecutorError::UnsupportedFormat(ref message)
                    if message == seaglass_data_io::file_formats::PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON
            ));
        }
    }

    #[test]
    fn json_streaming_source_loads_json_array_as_lazy_frame() {
        let file = test_temp_json_file(
            "array",
            r#"[{"name":"Alice","age":30},{"name":"Bob","age":25}]"#,
        );
        let source = JsonStreamingSource::new(file.path().to_string_lossy().into_owned());

        let dataframe = source.scan_lazy().unwrap().collect().unwrap();

        assert_eq!(dataframe.height(), 2);
        assert_eq!(
            dataframe.column("name").unwrap().str().unwrap().get(0),
            Some("Alice")
        );
    }

    #[test]
    fn json_streaming_source_loads_ndjson_as_lazy_frame() {
        let file = test_temp_json_file(
            "ndjson",
            "{\"name\":\"Alice\",\"age\":30}\n{\"name\":\"Bob\",\"age\":25}\n",
        );
        let source = JsonStreamingSource::new(file.path().to_string_lossy().into_owned());

        let dataframe = source.scan_lazy().unwrap().collect().unwrap();

        assert_eq!(dataframe.height(), 2);
        assert_eq!(
            dataframe.column("age").unwrap().i64().unwrap().get(1),
            Some(25)
        );
    }

    #[test]
    fn json_streaming_source_rejects_malformed_json() {
        let file = test_temp_json_file("malformed", r#"{"name":"Alice""#);
        let source = JsonStreamingSource::new(file.path().to_string_lossy().into_owned());

        let error = match source.scan_lazy() {
            Ok(_) => panic!("malformed JSON should fail closed"),
            Err(error) => error,
        };
        let message = error.to_string();
        assert!(
            message.contains("Failed to read JSON"),
            "expected JSON parse failure, got: {message}"
        );
    }

    #[test]
    fn json_source_reports_metadata_estimate() {
        let file = test_temp_json_file(
            "estimate",
            r#"[{"name":"Alice","age":30},{"name":"Bob","age":25}]"#,
        );
        let source = JsonStreamingSource::new(file.path().to_string_lossy().into_owned());
        let estimate = source.estimated_chunks(10);

        assert_eq!(estimate, StreamingChunkEstimate::Known { chunks: 1 });
    }

    #[test]
    fn missing_json_source_reports_structured_unknown_estimate() {
        let source = JsonStreamingSource::new("missing.json".to_string());
        let estimate = source.estimated_chunks(100);

        match estimate {
            StreamingChunkEstimate::Unknown { reason } => {
                assert!(reason.contains("json metadata unavailable"));
            }
            other => panic!("expected unknown estimate for missing JSON, got {other:?}"),
        }
    }

    #[test]
    fn xml_streaming_source_loads_generated_dataset_as_lazy_frame() {
        let file = test_temp_file(
            "generated-xml",
            ".xml",
            r#"<dataset><metadata><column_count>2</column_count><row_count>2</row_count></metadata><data><row><name>Alice</name><age>30</age></row><row><name>Bob</name><age>25</age></row></data></dataset>"#,
        );
        let source = XmlStreamingSource::new(file.path().to_string_lossy().into_owned());

        let dataframe = source.scan_lazy().unwrap().collect().unwrap();

        assert_eq!(dataframe.height(), 2);
        assert_eq!(
            dataframe.column("name").unwrap().str().unwrap().get(0),
            Some("Alice")
        );
    }

    #[test]
    fn xml_streaming_source_rejects_arbitrary_xml() {
        let file = test_temp_file("arbitrary-xml", ".xml", "<root><item>Alice</item></root>");
        let source = XmlStreamingSource::new(file.path().to_string_lossy().into_owned());

        let error = match source.scan_lazy() {
            Ok(_) => panic!("arbitrary XML should fail closed"),
            Err(error) => error,
        };
        let message = error.to_string();
        assert!(
            message.contains("only Seaglass-generated XML datasets"),
            "expected generated-shape XML boundary error, got: {message}"
        );
    }

    #[test]
    fn xml_source_reports_metadata_estimate() {
        let file = test_temp_file(
            "xml-estimate",
            ".xml",
            r#"<dataset><metadata><column_count>2</column_count><row_count>1</row_count></metadata><data><row><name>Alice</name><age>30</age></row></data></dataset>"#,
        );
        let source = XmlStreamingSource::new(file.path().to_string_lossy().into_owned());
        let estimate = source.estimated_chunks(10);

        assert_eq!(estimate, StreamingChunkEstimate::Known { chunks: 1 });
    }
}
