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
const DEFAULT_CHUNK_COUNT_OFFSET: usize = 1;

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
    match request.total_row_count.checked_div(request.chunk_row_count) {
        Some(chunk_count) => StreamingChunkEstimate::Known {
            chunks: chunk_count.saturating_add(DEFAULT_CHUNK_COUNT_OFFSET),
        },
        None => StreamingChunkEstimate::Unknown {
            reason: "streaming chunk size must be greater than zero".to_string(),
        },
    }
}

pub fn estimate_streaming_chunks_from_bytes(
    request: StreamingByteEstimateRequest<'_>,
) -> StreamingChunkEstimate {
    let estimated_rows = match request.byte_count.checked_div(request.estimated_row_bytes) {
        Some(rows) => rows,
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

fn processed_chunk_number(input: StreamingChunkEstimateRequest) -> Option<usize> {
    input.total_row_count.checked_div(input.chunk_row_count)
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
    delimiter: Option<u8>,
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
            delimiter: None,
            source_port,
        }
    }

    pub fn with_delimiter(mut self, delimiter: u8) -> Self {
        self.delimiter = Some(delimiter);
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
        let observation = observe_source(self.source_port.as_ref(), &self.path)?;
        let source = std::io::Cursor::new(observation.bytes.to_vec());

        let mut read_opts = csv_read_options(self.has_header);

        if let Some(delim) = self.delimiter {
            read_opts = read_opts.with_parse_options(csv_parse_options().with_separator(delim));
        }

        let df = read_opts
            .into_reader_with_file_handle(source)
            .finish()
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to read CSV: {e}")))?;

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
        }
    }
}

/// Iterator for processing data in chunks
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
                let chunk_number = processed_chunk_number(StreamingChunkEstimateRequest {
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
    const ESTIMATE_EXPECTED_CHUNKS: usize = 3;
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
    fn streaming_chunk_request_reports_known_count() {
        let estimate = estimate_streaming_chunks_from_rows(StreamingChunkEstimateRequest {
            total_row_count: ESTIMATE_ROW_COUNT,
            chunk_row_count: ESTIMATE_CHUNK_ROW_COUNT,
        });

        assert_eq!(
            estimate,
            StreamingChunkEstimate::Known {
                chunks: ESTIMATE_EXPECTED_CHUNKS
            }
        );
    }

    #[test]
    fn streaming_chunk_request_reports_zero_chunk_reason() {
        let estimate = estimate_streaming_chunks_from_rows(StreamingChunkEstimateRequest {
            total_row_count: ESTIMATE_ROW_COUNT,
            chunk_row_count: ZERO_CHUNK_ROW_COUNT,
        });

        assert_eq!(
            estimate,
            StreamingChunkEstimate::Unknown {
                reason: "streaming chunk size must be greater than zero".to_string()
            }
        );
    }

    #[test]
    fn streaming_byte_request_reports_known_count() {
        let estimate = estimate_streaming_chunks_from_bytes(StreamingByteEstimateRequest {
            byte_count: BYTE_ESTIMATE_BYTES,
            estimated_row_bytes: BYTE_ESTIMATE_ROW_BYTES,
            chunk_row_count: ESTIMATE_CHUNK_ROW_COUNT,
            source_name: "test",
        });

        assert_eq!(
            estimate,
            StreamingChunkEstimate::Known {
                chunks: ESTIMATE_EXPECTED_CHUNKS
            }
        );
    }

    #[test]
    fn streaming_byte_request_rejects_zero_row_width() {
        let estimate = estimate_streaming_chunks_from_bytes(StreamingByteEstimateRequest {
            byte_count: BYTE_ESTIMATE_BYTES,
            estimated_row_bytes: ZERO_ROW_BYTES,
            chunk_row_count: ESTIMATE_CHUNK_ROW_COUNT,
            source_name: "test",
        });

        match estimate {
            StreamingChunkEstimate::Unknown { reason } => {
                assert!(reason.contains("estimated row bytes"));
            }
            other => panic!("expected unknown estimate for invalid byte request, got {other:?}"),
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
            excel_sheet_name: None,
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
