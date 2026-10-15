use super::*;
use crate::executor::output_path_policy::{open_default_output_file, validate_default_output_path};
use seaglass_dataframe_model::polars_engine::InMemoryCollect;
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::sync::atomic::{AtomicU64, Ordering};

static STREAMING_OUTPUT_TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub(super) fn create_chunk_writer(
    format: StreamingSinkFormat,
    output_path: RelativeOutputPath,
) -> Result<Box<dyn ChunkWriter>, ExecutorError> {
    validate_default_output_path(&output_path, STREAMING_SINK_DENY_OVERWRITE)?;
    match format {
        StreamingSinkFormat::Csv => Ok(Box::new(CsvChunkWriter::new(output_path))),
        StreamingSinkFormat::Parquet => Ok(Box::new(ParquetChunkWriter::new(output_path)?)),
        StreamingSinkFormat::Json => Ok(Box::new(JsonChunkWriter::new(output_path))),
        StreamingSinkFormat::Xml => Ok(Box::new(XmlChunkWriter::new(output_path))),
    }
}

fn temporary_streaming_output_path(
    target: &RelativeOutputPath,
) -> Result<RelativeOutputPath, ExecutorError> {
    let sequence = STREAMING_OUTPUT_TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let suffix = format!(
        ".{}.{}.{}",
        std::process::id(),
        sequence,
        STREAMING_OUTPUT_TEMP_EXTENSION
    );
    target.with_appended_suffix(&suffix)
}

fn create_streaming_temp_file(
    target: &RelativeOutputPath,
) -> Result<(RelativeOutputPath, File), ExecutorError> {
    HostStreamingSinkIoAdapter.create_temp_file(target)
}

fn cleanup_streaming_temp_file(temp_path: &RelativeOutputPath) -> Result<(), ExecutorError> {
    HostStreamingSinkIoAdapter.cleanup_temp_file(temp_path)
}

fn commit_streaming_temp_output(
    temp_path: &RelativeOutputPath,
    target: &RelativeOutputPath,
) -> Result<(), ExecutorError> {
    HostStreamingSinkIoAdapter.commit_temp_output(temp_path, target)
}

/// r[impl pipeline-execution.streaming-io-capability-boundary.scenario.shell-adapter]
struct HostStreamingSinkIoAdapter;

/// r[impl pipeline-execution.streaming-io-port-boundary.shell]
impl super::super::io::SinkPort for HostStreamingSinkIoAdapter {
    fn exists(
        &self,
        location: &super::super::io::SinkLocation,
    ) -> Result<bool, super::super::io::SinkError> {
        std::path::Path::new(&location.0)
            .try_exists()
            .map_err(|error| super::super::io::SinkError::Metadata {
                location: location.0.clone(),
                reason: error.to_string(),
            })
    }

    fn commit(
        &self,
        staged: &super::super::io::SinkLocation,
        target: &super::super::io::SinkLocation,
    ) -> Result<(), super::super::io::SinkError> {
        std::fs::rename(&staged.0, &target.0).map_err(|error| super::super::io::SinkError::Commit {
            reason: error.to_string(),
        })
    }

    fn cleanup(
        &self,
        staged: &super::super::io::SinkLocation,
    ) -> Result<(), super::super::io::SinkError> {
        std::fs::remove_file(&staged.0).map_err(|error| super::super::io::SinkError::Cleanup {
            reason: error.to_string(),
        })
    }
}

impl HostStreamingSinkIoAdapter {
    fn create_temp_file(
        &self,
        target: &RelativeOutputPath,
    ) -> Result<(RelativeOutputPath, File), ExecutorError> {
        let temp_path = temporary_streaming_output_path(target)?;
        let facts = lifecycle_facts(target, &temp_path);
        let plan = plan_streaming_sink_open(StreamingSinkOpenRequest {
            target_path: target,
            temp_path: &temp_path,
            allow_overwrite: STREAMING_SINK_DENY_OVERWRITE,
            facts,
        })?;
        self.apply_open_plan(&plan)?;
        let resolved_temp = validate_default_output_path(plan.temp_path, plan.allow_overwrite)?;
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&resolved_temp)
            .map_err(ExecutorError::from)?;
        Ok((temp_path, file))
    }

    fn cleanup_temp_file(&self, temp_path: &RelativeOutputPath) -> Result<(), ExecutorError> {
        let plan = plan_streaming_sink_cleanup(StreamingSinkCleanupRequest {
            temp_path,
            temp_exists: path_exists_fact(temp_path, "streaming temp cleanup"),
        })?;
        if plan.remove_temp {
            self.remove_temp_path(plan.temp_path)?;
        }
        Ok(())
    }

    fn commit_temp_output(
        &self,
        temp_path: &RelativeOutputPath,
        target: &RelativeOutputPath,
    ) -> Result<(), ExecutorError> {
        let facts = lifecycle_facts(target, temp_path);
        let plan = plan_streaming_sink_commit(StreamingSinkCommitRequest {
            target_path: target,
            temp_path,
            allow_overwrite: STREAMING_SINK_DENY_OVERWRITE,
            facts,
        })?;
        let resolved_target =
            match validate_default_output_path(plan.target_path, plan.allow_overwrite) {
                Ok(path) => path,
                Err(error) => {
                    self.cleanup_temp_file(plan.temp_path)?;
                    return Err(error);
                }
            };

        let staged_location = sink_location(plan.temp_path);
        let target_location =
            super::super::io::SinkLocation(resolved_target.to_string_lossy().into_owned());
        if let Err(error) =
            super::super::io::SinkPort::commit(self, &staged_location, &target_location)
        {
            self.cleanup_temp_file(plan.temp_path)?;
            return Err(sink_executor_error(error));
        }
        Ok(())
    }

    fn apply_open_plan(&self, plan: &StreamingSinkOpenPlan<'_>) -> Result<(), ExecutorError> {
        if plan.remove_existing_temp {
            self.remove_temp_path(plan.temp_path)?;
        }
        Ok(())
    }

    fn remove_temp_path(&self, temp_path: &RelativeOutputPath) -> Result<(), ExecutorError> {
        super::super::io::SinkPort::cleanup(self, &sink_location(temp_path))
            .map_err(sink_executor_error)
    }
}

fn lifecycle_facts(
    target: &RelativeOutputPath,
    temp_path: &RelativeOutputPath,
) -> StreamingSinkLifecycleFacts {
    StreamingSinkLifecycleFacts {
        target_exists: path_exists_fact(target, "streaming target metadata"),
        temp_exists: path_exists_fact(temp_path, "streaming temp metadata"),
        progress: StreamingIoFact::known(StreamingSinkProgressFact::NotRequested),
    }
}

fn sink_executor_error(error: super::super::io::SinkError) -> ExecutorError {
    ExecutorError::from(std::io::Error::other(error.to_string()))
}

fn sink_location(path: &RelativeOutputPath) -> super::super::io::SinkLocation {
    super::super::io::SinkLocation(path.as_path().to_string_lossy().into_owned())
}

fn path_exists_fact(path: &RelativeOutputPath, context: &str) -> StreamingIoFact<bool> {
    match super::super::io::SinkPort::exists(&HostStreamingSinkIoAdapter, &sink_location(path)) {
        Ok(exists) => StreamingIoFact::known(exists),
        Err(error) => StreamingIoFact::unavailable(format!("{context}: {error}")),
    }
}

fn write_staged_bytes(writer: &mut dyn Write, bytes: &[u8]) -> Result<(), ExecutorError> {
    writer
        .write_all(bytes)
        .map_err(|error| ExecutorError::IoError(format!("Failed to write to file: {error}")))
}

fn finish_buffered_streaming_file(
    mut writer: BufWriter<File>,
    temp_path: RelativeOutputPath,
    target: &RelativeOutputPath,
    context: &str,
) -> Result<(), ExecutorError> {
    let flush_result = writer.flush().map_err(|error| {
        ExecutorError::IoError(format!("Failed to flush {context} writer: {error}"))
    });
    let file_result = flush_result.and_then(|()| {
        writer.into_inner().map_err(|error| {
            ExecutorError::IoError(format!("Failed to finish {context} writer: {error}"))
        })
    });
    let file = match file_result {
        Ok(file) => file,
        Err(error) => {
            cleanup_streaming_temp_file(&temp_path)?;
            return Err(error);
        }
    };
    let sync_result = file.sync_all();
    drop(file);
    if let Err(error) = sync_result {
        cleanup_streaming_temp_file(&temp_path)?;
        return Err(ExecutorError::IoError(format!(
            "Failed to sync {context} writer: {error}"
        )));
    }
    commit_streaming_temp_output(&temp_path, target)
}

/// CSV chunk writer
struct CsvChunkWriter {
    target_path: RelativeOutputPath,
    temp_path: Option<RelativeOutputPath>,
    writer: Option<BufWriter<File>>,
    header_written: bool,
    delimiter: u8,
}

impl CsvChunkWriter {
    fn new(path: RelativeOutputPath) -> Self {
        Self {
            target_path: path,
            temp_path: None,
            writer: None,
            header_written: false,
            delimiter: b',',
        }
    }

    fn ensure_writer(&mut self) -> Result<&mut BufWriter<File>, ExecutorError> {
        if self.writer.is_none() {
            let (temp_path, file) = create_streaming_temp_file(&self.target_path)?;
            self.temp_path = Some(temp_path);
            self.writer = Some(BufWriter::new(file));
        }
        self.writer.as_mut().ok_or_else(|| {
            ExecutorError::IoError("Failed to initialize CSV streaming writer".to_string())
        })
    }

    fn abort_temp_output(&mut self) -> Result<(), ExecutorError> {
        drop(self.writer.take());
        if let Some(temp_path) = self.temp_path.take() {
            cleanup_streaming_temp_file(&temp_path)?;
        }
        Ok(())
    }
}

impl ChunkWriter for CsvChunkWriter {
    fn write_chunk(&mut self, chunk: &DataFrame) -> Result<(), ExecutorError> {
        // Convert chunk to CSV string
        // Pre-allocate buffer with estimated capacity (100 bytes per row is typical for CSV)
        let estimated_capacity_bytes = chunk.height().saturating_mul(CSV_ESTIMATED_ROW_BYTES);
        let mut buffer = Vec::with_capacity(estimated_capacity_bytes);
        CsvWriter::new(&mut buffer)
            .include_header(!self.header_written)
            .with_separator(self.delimiter)
            .finish(&mut chunk.clone())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write CSV chunk: {e}")))?;

        let write_result = write_staged_bytes(self.ensure_writer()?, &buffer);
        if let Err(error) = write_result {
            self.abort_temp_output()?;
            return Err(error);
        }

        self.header_written = true;
        Ok(())
    }

    fn finalize(mut self: Box<Self>) -> Result<(), ExecutorError> {
        let Some(writer) = self.writer.take() else {
            return Ok(());
        };
        let Some(temp_path) = self.temp_path.take() else {
            return Err(ExecutorError::IoError(
                "CSV streaming writer lost temporary output identity".to_string(),
            ));
        };
        finish_buffered_streaming_file(writer, temp_path, &self.target_path, "CSV")
    }
}

/// Pure: concatenate multiple DataFrames into one
fn concat_dataframes(chunks: &[DataFrame]) -> Result<DataFrame, ExecutorError> {
    let lazy_chunks: Vec<_> = chunks.iter().map(|df| df.clone().lazy()).collect();
    let union_args = UnionArgs {
        parallel: true,
        rechunk: false,
        to_supertypes: false,
        diagonal: false,
        strict: false,
        from_partitioned_ds: false,
        maintain_order: true,
    };
    concat(&lazy_chunks, union_args)
        .map(|lazy_frame| lazy_frame.collect_in_memory())?
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to concatenate chunks: {e}")))
}

/// Shell: write a DataFrame to a parquet file and clean a failed artifact.
fn write_parquet_cleanup_safe(
    df: &DataFrame,
    path: &RelativeOutputPath,
) -> Result<(), ExecutorError> {
    let write_result = write_parquet_direct(df, path);
    if write_result.is_err() {
        cleanup_streaming_temp_file(path)?;
    }
    write_result
}

fn write_parquet_direct(df: &DataFrame, path: &RelativeOutputPath) -> Result<(), ExecutorError> {
    let file = open_default_output_file(path, false)
        .map_err(|e| ExecutorError::IoError(format!("Failed to create parquet file: {e}")))?;
    ParquetWriter::new(file)
        .with_compression(ParquetCompression::Snappy)
        .finish(&mut df.clone())
        .map(|_| ())
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write Parquet: {e}")))
}

fn write_parquet_atomic(df: &DataFrame, path: &RelativeOutputPath) -> Result<(), ExecutorError> {
    let temp_path = temporary_streaming_output_path(path)?;
    if temp_path.as_path().exists() {
        std::fs::remove_file(temp_path.as_path()).map_err(ExecutorError::from)?;
    }
    write_parquet_cleanup_safe(df, &temp_path)?;
    commit_streaming_temp_output(&temp_path, path)
}

/// Shell: read a DataFrame from a parquet file
fn read_parquet(path: &std::path::Path) -> Result<DataFrame, ExecutorError> {
    let file = File::open(path)
        .map_err(|e| ExecutorError::IoError(format!("Failed to open parquet file: {e}")))?;
    ParquetReader::new(file)
        .finish()
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to read parquet file: {e}")))
}

fn cleanup_parquet_chunk_files(chunk_files: &[RelativeOutputPath]) {
    for chunk_file in chunk_files {
        if let Err(cleanup_error) = std::fs::remove_file(chunk_file.as_path()) {
            tracing::debug!(
                "Failed to clean up temporary chunk file '{}': {cleanup_error}",
                chunk_file.display()
            );
        }
    }
}

/// Parquet chunk writer
struct ParquetChunkWriter {
    path: RelativeOutputPath,
    chunks: Vec<DataFrame>,
    max_chunks_in_memory: usize,
    chunk_files: Vec<RelativeOutputPath>,
}

impl ParquetChunkWriter {
    fn new(path: RelativeOutputPath) -> Result<Self, ExecutorError> {
        validate_default_output_path(&path, false)?;
        Ok(Self {
            path,
            chunks: Vec::with_capacity(PARQUET_MAX_CHUNKS_IN_MEMORY),
            max_chunks_in_memory: PARQUET_MAX_CHUNKS_IN_MEMORY,
            chunk_files: Vec::with_capacity(PARQUET_CHUNK_FILES_INITIAL_CAPACITY),
        })
    }

    fn write_batch(&mut self) -> Result<(), ExecutorError> {
        if self.chunks.is_empty() {
            return Ok(());
        }

        let combined = concat_dataframes(&self.chunks)?;
        let chunk_path = self
            .path
            .with_appended_suffix(&format!(".chunk{}", self.chunk_files.len()))?;
        write_parquet_cleanup_safe(&combined, &chunk_path)?;

        self.chunk_files.push(chunk_path);
        self.chunks.clear();
        Ok(())
    }
}

impl ChunkWriter for ParquetChunkWriter {
    fn write_chunk(&mut self, chunk: &DataFrame) -> Result<(), ExecutorError> {
        self.chunks.push(chunk.clone());

        // Write batch if we've accumulated enough chunks
        if self.chunks.len() >= self.max_chunks_in_memory {
            self.write_batch()?;
        }

        Ok(())
    }

    fn finalize(mut self: Box<Self>) -> Result<(), ExecutorError> {
        self.write_batch()?;

        if self.chunk_files.is_empty() {
            return Err(ExecutorError::DataLoading(
                "Cannot finalize Parquet stream without any chunks; output schema is unavailable"
                    .to_string(),
            ));
        }

        if self.chunk_files.len() == 1 {
            let commit_result = commit_streaming_temp_output(&self.chunk_files[0], &self.path);
            if commit_result.is_err() {
                cleanup_parquet_chunk_files(&self.chunk_files);
            }
            return commit_result;
        }

        if self.chunk_files.len() > 1 {
            let all_chunks: Vec<DataFrame> = match self
                .chunk_files
                .iter()
                .map(|path| read_parquet(path.as_path()))
                .collect::<Result<_, _>>()
            {
                Ok(chunks) => chunks,
                Err(error) => {
                    cleanup_parquet_chunk_files(&self.chunk_files);
                    return Err(error);
                }
            };

            let final_df = match concat_dataframes(&all_chunks) {
                Ok(dataframe) => dataframe,
                Err(error) => {
                    cleanup_parquet_chunk_files(&self.chunk_files);
                    return Err(error);
                }
            };
            if let Err(error) = write_parquet_atomic(&final_df, &self.path) {
                cleanup_parquet_chunk_files(&self.chunk_files);
                return Err(error);
            }

            cleanup_parquet_chunk_files(&self.chunk_files);
        }

        Ok(())
    }
}

/// JSON chunk writer (writes newline-delimited JSON)
struct JsonChunkWriter {
    target_path: RelativeOutputPath,
    temp_path: Option<RelativeOutputPath>,
    writer: Option<BufWriter<File>>,
}

impl JsonChunkWriter {
    fn new(path: RelativeOutputPath) -> Self {
        Self {
            target_path: path,
            temp_path: None,
            writer: None,
        }
    }

    fn ensure_writer(&mut self) -> Result<&mut BufWriter<File>, ExecutorError> {
        if self.writer.is_none() {
            let (temp_path, file) = create_streaming_temp_file(&self.target_path)?;
            self.temp_path = Some(temp_path);
            self.writer = Some(BufWriter::new(file));
        }
        self.writer.as_mut().ok_or_else(|| {
            ExecutorError::IoError("Failed to initialize JSON streaming writer".to_string())
        })
    }

    fn abort_temp_output(&mut self) -> Result<(), ExecutorError> {
        drop(self.writer.take());
        if let Some(temp_path) = self.temp_path.take() {
            cleanup_streaming_temp_file(&temp_path)?;
        }
        Ok(())
    }
}

impl ChunkWriter for JsonChunkWriter {
    fn write_chunk(&mut self, chunk: &DataFrame) -> Result<(), ExecutorError> {
        // Convert to newline-delimited JSON
        // Pre-allocate buffer with estimated capacity (200 bytes per row for JSON)
        let estimated_capacity_bytes = chunk.height().saturating_mul(JSON_ESTIMATED_ROW_BYTES);
        let mut buffer = Vec::with_capacity(estimated_capacity_bytes);
        JsonWriter::new(&mut buffer)
            .with_json_format(JsonFormat::JsonLines)
            .finish(&mut chunk.clone())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write JSON chunk: {e}")))?;

        let write_result = write_staged_bytes(self.ensure_writer()?, &buffer);
        if let Err(error) = write_result {
            self.abort_temp_output()?;
            return Err(error);
        }

        Ok(())
    }

    fn finalize(mut self: Box<Self>) -> Result<(), ExecutorError> {
        let Some(writer) = self.writer.take() else {
            return Ok(());
        };
        let Some(temp_path) = self.temp_path.take() else {
            return Err(ExecutorError::IoError(
                "JSON streaming writer lost temporary output identity".to_string(),
            ));
        };
        finish_buffered_streaming_file(writer, temp_path, &self.target_path, "JSON")
    }
}

/// Content of a single XML cell (pure data, no I/O)
enum XmlCellContent {
    Null,
    Value(String),
}

/// Content of a single XML row (pure data, no I/O)
struct XmlRowContent {
    cells: Vec<(String, XmlCellContent)>,
}

/// Extract row data from a DataFrame chunk (pure function, no I/O)
fn extract_xml_rows(chunk: &DataFrame) -> Result<Vec<XmlRowContent>, ExecutorError> {
    debug_assert_eq!(chunk.columns().len(), chunk.width());
    debug_assert!(chunk.height() == 0 || chunk.width() > 0);
    let columns = chunk.columns();
    validate_xml_column_names(columns)?;
    let height = chunk.height();
    let mut rows = Vec::with_capacity(height);

    for row_index in 0..height {
        let mut cells = Vec::with_capacity(columns.len());

        for column in columns.iter() {
            let column_name = column.name().as_str().to_string();
            let cell_value = column.get(row_index).map_err(|e| {
                ExecutorError::DataLoading(format!("Failed to get cell value: {e}"))
            })?;

            let content = match cell_value {
                AnyValue::Null => XmlCellContent::Null,
                _ => XmlCellContent::Value(format_xml_value(cell_value)),
            };

            cells.push((column_name, content));
        }

        rows.push(XmlRowContent { cells });
    }

    Ok(rows)
}

/// Pure: validate that DataFrame columns can be emitted as simple XML elements.
fn validate_xml_column_names(columns: &[Column]) -> Result<(), ExecutorError> {
    for column in columns {
        let name = column.name().as_str();
        if !is_supported_xml_element_name(name) {
            return Err(ExecutorError::DataLoading(
                "generated XML column names must be simple element names".to_string(),
            ));
        }
    }
    Ok(())
}

fn is_supported_xml_element_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|char| char.is_ascii_alphanumeric() || matches!(char, '_' | '-'))
}

/// XML chunk writer
struct XmlChunkWriter {
    target_path: RelativeOutputPath,
    temp_path: Option<RelativeOutputPath>,
    writer: Option<Writer<BufWriter<File>>>,
    header_written: bool,
    #[allow(dead_code)] // Reserved for future schema writing support
    schema_written: bool,
    chunk_count: usize,
}

impl XmlChunkWriter {
    fn new(path: RelativeOutputPath) -> Self {
        Self {
            target_path: path,
            temp_path: None,
            writer: None,
            header_written: false,
            schema_written: false,
            chunk_count: 0,
        }
    }

    fn ensure_writer(&mut self) -> Result<&mut Writer<BufWriter<File>>, ExecutorError> {
        if self.writer.is_none() {
            let (temp_path, file) = create_streaming_temp_file(&self.target_path)?;
            self.temp_path = Some(temp_path);
            self.writer = Some(Writer::new(BufWriter::new(file)));
        }
        self.writer.as_mut().ok_or_else(|| {
            ExecutorError::IoError("Failed to initialize XML streaming writer".to_string())
        })
    }

    fn abort_temp_output(&mut self) -> Result<(), ExecutorError> {
        drop(self.writer.take());
        if let Some(temp_path) = self.temp_path.take() {
            cleanup_streaming_temp_file(&temp_path)?;
        }
        self.header_written = false;
        Ok(())
    }

    fn write_header(&mut self) -> Result<(), ExecutorError> {
        let writer = self.ensure_writer()?;
        writer
            .write_event(Event::Start(BytesStart::new("dataset")))
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write XML start: {e}")))?;

        // r[impl generated-xml-streaming.schema-compatible-output]
        writer
            .write_event(Event::Empty(BytesStart::new("metadata")))
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write metadata: {e}")))?;

        writer
            .write_event(Event::Start(BytesStart::new("data")))
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write data start: {e}")))?;

        self.header_written = true;
        Ok(())
    }

    fn write_rows(&mut self, rows: &[XmlRowContent]) -> Result<(), ExecutorError> {
        if !self.header_written {
            self.write_header()?;
        }

        let writer = self.ensure_writer()?;
        for row in rows {
            writer
                .write_event(Event::Start(BytesStart::new("row")))
                .map_err(|e| {
                    ExecutorError::DataLoading(format!("Failed to write row start: {e}"))
                })?;

            for (column_name, cell) in &row.cells {
                write_xml_cell(writer, column_name, cell)?;
            }

            writer
                .write_event(Event::End(BytesEnd::new("row")))
                .map_err(|e| ExecutorError::DataLoading(format!("Failed to write row end: {e}")))?;
        }
        Ok(())
    }

    fn write_footer(&mut self) -> Result<(), ExecutorError> {
        if !self.header_written {
            self.write_header()?;
        }
        let writer = self.ensure_writer()?;
        writer
            .write_event(Event::End(BytesEnd::new("data")))
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write data end: {e}")))?;

        writer
            .write_event(Event::End(BytesEnd::new("dataset")))
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write dataset end: {e}")))?;
        Ok(())
    }
}

fn write_xml_cell(
    writer: &mut Writer<BufWriter<File>>,
    column_name: &str,
    cell: &XmlCellContent,
) -> Result<(), ExecutorError> {
    match cell {
        XmlCellContent::Null => {
            let mut elem = BytesStart::new(column_name);
            elem.push_attribute(("null", "true"));
            writer.write_event(Event::Empty(elem)).map_err(|e| {
                ExecutorError::DataLoading(format!("Failed to write null value: {e}"))
            })?;
        }
        XmlCellContent::Value(value_str) => {
            writer
                .write_event(Event::Start(BytesStart::new(column_name)))
                .map_err(|e| {
                    ExecutorError::DataLoading(format!("Failed to write column start: {e}"))
                })?;

            writer
                .write_event(Event::Text(BytesText::new(value_str)))
                .map_err(|e| ExecutorError::DataLoading(format!("Failed to write value: {e}")))?;

            writer
                .write_event(Event::End(BytesEnd::new(column_name)))
                .map_err(|e| {
                    ExecutorError::DataLoading(format!("Failed to write column end: {e}"))
                })?;
        }
    }
    Ok(())
}

impl ChunkWriter for XmlChunkWriter {
    fn write_chunk(&mut self, chunk: &DataFrame) -> Result<(), ExecutorError> {
        let rows = extract_xml_rows(chunk)?;
        if let Err(error) = self.write_rows(&rows) {
            self.abort_temp_output()?;
            return Err(error);
        }

        self.chunk_count = self.chunk_count.saturating_add(1);
        Ok(())
    }

    fn finalize(mut self: Box<Self>) -> Result<(), ExecutorError> {
        if let Err(error) = self.write_footer() {
            self.abort_temp_output()?;
            return Err(error);
        }

        let Some(writer) = self.writer.take() else {
            return Err(ExecutorError::IoError(
                "XML streaming writer lost buffered writer".to_string(),
            ));
        };
        let Some(temp_path) = self.temp_path.take() else {
            return Err(ExecutorError::IoError(
                "XML streaming writer lost temporary output identity".to_string(),
            ));
        };
        let buffered = writer.into_inner();
        finish_buffered_streaming_file(buffered, temp_path, &self.target_path, "XML")
    }
}

/// Format a Polars AnyValue for XML output (streaming version)
fn format_xml_value(value: AnyValue) -> String {
    match value {
        AnyValue::Null => String::new(),
        AnyValue::Boolean(b) => b.to_string(),
        AnyValue::Int8(i) => i.to_string(),
        AnyValue::Int16(i) => i.to_string(),
        AnyValue::Int32(i) => i.to_string(),
        AnyValue::Int64(i) => i.to_string(),
        AnyValue::UInt8(i) => i.to_string(),
        AnyValue::UInt16(i) => i.to_string(),
        AnyValue::UInt32(i) => i.to_string(),
        AnyValue::UInt64(i) => i.to_string(),
        AnyValue::Float32(f) => f.to_string(),
        AnyValue::Float64(f) => f.to_string(),
        AnyValue::String(s) => s.to_string(),
        AnyValue::StringOwned(s) => s.as_str().to_string(),
        AnyValue::Date(d) => d.to_string(),
        AnyValue::Datetime(dt, _, _) => dt.to_string(),
        _ => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_data_io::json::read_json_to_dataframe;
    use seaglass_data_io::xml::read_generated_xml_to_dataframe;

    #[derive(Debug, Default)]
    struct ShortWriter;

    impl Write for ShortWriter {
        fn write(&mut self, _buffer: &[u8]) -> std::io::Result<usize> {
            Ok(0)
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn staged_write_reports_short_write_as_infrastructure_error() {
        let error = write_staged_bytes(&mut ShortWriter, b"partial")
            .expect_err("short write must fail before publication");

        assert!(matches!(error, ExecutorError::IoError(_)));
    }

    /// Build a small test DataFrame with the given rows.
    fn make_chunk(names: &[&str], ages: &[i32]) -> DataFrame {
        df! {
            "name" => names,
            "age"  => ages,
        }
        .unwrap()
    }

    fn make_special_character_chunk() -> DataFrame {
        df! {
            "name" => ["A&B <C> \"D'"],
            "age" => [30],
        }
        .unwrap()
    }

    fn make_invalid_xml_column_chunk() -> DataFrame {
        df! {
            "not simple" => ["Alice"],
        }
        .unwrap()
    }

    fn test_temp_dir() -> tempfile::TempDir {
        let scratch_root = std::path::Path::new("target/tmp");
        std::fs::create_dir_all(scratch_root).expect("create streaming writer scratch directory");
        tempfile::Builder::new()
            .tempdir_in(scratch_root)
            .expect("create tempdir")
    }

    fn relative_output_path(dir: &tempfile::TempDir, file_name: &str) -> RelativeOutputPath {
        let path = dir.path().join(file_name);
        let current_dir = std::env::current_dir().expect("current directory should resolve");
        let relative_path = path
            .strip_prefix(&current_dir)
            .expect("streaming writer temp path should be under repo root");
        RelativeOutputPath::new(relative_path).expect("test output path should be relative")
    }

    fn deny_after_one_row_limits() -> StreamingSinkLimits {
        const ONE_ROW_LIMIT: usize = 1;
        StreamingSinkLimits {
            max_rows: ONE_ROW_LIMIT,
            max_chunk_rows: ONE_ROW_LIMIT,
            ..StreamingSinkLimits::default()
        }
    }

    fn make_empty_column_chunk() -> DataFrame {
        df! {
            "" => [1i32],
        }
        .unwrap()
    }

    #[test]
    fn streaming_sink_policy_accepts_supported_format() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "policy.csv");
        let format = validate_streaming_sink_policy(StreamingSinkPolicyRequest {
            file_path: &path,
            format: "csv",
            limits: StreamingSinkLimits::default(),
        })
        .expect("supported streaming sink policy should pass");

        assert_eq!(format, StreamingSinkFormat::Csv);
    }

    #[test]
    fn preserves_streaming_sink_paths_reject_before_create_or_truncate() {
        let dir = test_temp_dir();
        let absent_path = relative_output_path(&dir, "absent.pr");
        let existing_path = relative_output_path(&dir, "existing.prb");
        std::fs::write(existing_path.as_path(), "preserve-me")
            .expect("existing target should write");

        for path in [&absent_path, &existing_path] {
            let error = match StreamingWriter::new(path.clone(), "csv") {
                Ok(_) => panic!("Preserves streaming sink must fail closed"),
                Err(error) => error,
            };
            assert!(matches!(
                error,
                ExecutorError::UnsupportedFormat(ref message)
                    if message == PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON
            ));
        }

        assert!(!absent_path.as_path().exists());
        assert_eq!(
            std::fs::read_to_string(existing_path.as_path())
                .expect("existing target should remain"),
            "preserve-me"
        );
    }

    #[test]
    fn streaming_writer_rejects_unsupported_format_before_file_effects() {
        let dir = test_temp_dir();
        const UNSUPPORTED_FORMATS: [(&str, &str); 5] = [
            ("excel", "unsupported-excel.xlsx"),
            ("xls", "unsupported-legacy.xls"),
            ("yaml", "unsupported-yaml.yaml"),
            ("toml", "unsupported-toml.toml"),
            ("weird", "unsupported-unknown.weird"),
        ];

        for (format, file_name) in UNSUPPORTED_FORMATS {
            let path = relative_output_path(&dir, file_name);
            let error = match StreamingWriter::new(path.clone(), format) {
                Ok(_) => panic!("unsupported streaming sink format should fail closed"),
                Err(error) => error,
            };
            let message = error.to_string();

            assert!(
                message.contains("streaming") || message.contains(format),
                "expected streaming or format-specific error for {format}, got: {message}"
            );
            assert!(
                !path.as_path().exists(),
                "unsupported format {format} must not create output artifact"
            );
        }
    }

    #[test]
    fn streaming_writer_rejects_existing_output_without_overwrite() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "existing.csv");
        std::fs::write(path.as_path(), "existing\n").expect("seed existing output file");

        let error = match StreamingWriter::new(path.clone(), "csv") {
            Ok(_) => panic!("existing streaming output should require overwrite policy"),
            Err(error) => error,
        };
        let message = error.to_string();

        assert!(
            message.contains("existing output requires explicit overwrite policy"),
            "expected overwrite policy error, got: {message}"
        );
        let contents = std::fs::read_to_string(path.as_path()).expect("existing output remains");
        assert_eq!(contents, "existing\n");
    }

    #[test]
    fn streaming_writer_rejects_oversize_chunk_before_file_effects() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "oversize.csv");
        let mut writer =
            StreamingWriter::new_with_limits(path.clone(), "csv", deny_after_one_row_limits())
                .expect("writer construction should not inspect chunk bounds");

        let error = writer
            .write_chunk(&make_chunk(&["Alice", "Bob"], &[30, 25]))
            .expect_err("oversize chunk should fail before writer effects");
        let message = error.to_string();

        assert!(
            message
                .to_ascii_lowercase()
                .contains("memory budget exceeded"),
            "expected memory budget error, got: {message}"
        );
        assert!(
            !path.as_path().exists(),
            "oversize chunk must not create output artifact"
        );
    }

    #[test]
    fn streaming_writer_rejects_invalid_schema_before_file_effects() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "invalid-schema.csv");
        let mut writer = StreamingWriter::new(path.clone(), "csv")
            .expect("writer construction should pass before invalid chunk schema");

        let error = writer
            .write_chunk(&make_empty_column_chunk())
            .expect_err("empty column name should fail before writer effects");
        let message = error.to_string();

        assert!(
            message.contains("empty column name"),
            "expected empty column-name error, got: {message}"
        );
        assert!(
            !path.as_path().exists(),
            "invalid schema must not create output artifact"
        );
    }

    #[test]
    fn streaming_writer_csv_path_succeeds_through_host_adapter() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "adapter-success.csv");
        let mut writer = StreamingWriter::new(path.clone(), "csv")
            .expect("CSV streaming writer should construct through policy core");

        writer
            .write_chunk(&make_chunk(&["Alice"], &[30]))
            .expect("CSV streaming writer should write chunk");
        writer
            .finalize()
            .expect("CSV streaming writer should commit through host adapter");

        let output = std::fs::read_to_string(path.as_path()).expect("output should be readable");
        assert!(output.contains("name,age"));
        assert!(output.contains("Alice,30"));
    }

    #[test]
    fn host_adapter_commit_missing_temp_fails_without_target() {
        let dir = test_temp_dir();
        let target = relative_output_path(&dir, "missing-temp.csv");
        let temp = relative_output_path(&dir, "missing-temp.csv.streaming-tmp");

        let error = commit_streaming_temp_output(&temp, &target)
            .expect_err("missing temp output should fail before commit");
        assert!(matches!(error, ExecutorError::IoError(message) if message.contains("missing")));
        assert!(
            !target.as_path().exists(),
            "missing temp commit must not create target output"
        );
    }

    #[test]
    fn host_adapter_cleanup_remove_failure_is_structured() {
        let dir = test_temp_dir();
        let temp_dir_path = relative_output_path(&dir, "cleanup-directory.streaming-tmp");
        std::fs::create_dir(temp_dir_path.as_path()).expect("directory fixture should be created");

        let error = cleanup_streaming_temp_file(&temp_dir_path)
            .expect_err("remove_file should fail on a directory temp artifact");
        assert!(matches!(error, ExecutorError::Io(_)));
        assert!(
            temp_dir_path.as_path().is_dir(),
            "failed cleanup must not report partial success"
        );
        std::fs::remove_dir_all(temp_dir_path.as_path())
            .expect("directory fixture should clean up");
    }

    #[test]
    fn host_adapter_commit_parent_failure_cleans_temp_without_target() {
        let dir = test_temp_dir();
        let temp = relative_output_path(&dir, "parent-failure.csv.streaming-tmp");
        std::fs::write(temp.as_path(), "partial\n").expect("temp output should be seeded");
        let missing_parent_target = relative_output_path(&dir, "missing-parent/out.csv");

        let error = commit_streaming_temp_output(&temp, &missing_parent_target)
            .expect_err("missing target parent should reject commit");
        assert!(matches!(error, ExecutorError::OutputPathRejected { .. }));
        assert!(
            !temp.as_path().exists(),
            "failed commit should clean temporary artifact"
        );
        assert!(
            !missing_parent_target.as_path().exists(),
            "failed commit must not create final target"
        );
    }

    #[test]
    fn csv_chunk_writer_emits_exactly_one_header() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "out.csv");

        let mut writer: Box<dyn ChunkWriter> = Box::new(CsvChunkWriter::new(path.clone()));

        let chunk1 = make_chunk(&["Alice", "Bob"], &[30, 25]);
        let chunk2 = make_chunk(&["Charlie"], &[40]);

        writer.write_chunk(&chunk1).unwrap();
        writer.write_chunk(&chunk2).unwrap();
        writer.finalize().unwrap();

        let output = std::fs::read_to_string(path.as_path()).unwrap();
        let lines: Vec<&str> = output.lines().collect();

        // Header + 3 data rows = 4 lines
        assert_eq!(
            lines.len(),
            4,
            "expected 4 lines (1 header + 3 data), got:\n{output}"
        );
        assert_eq!(lines[0], "name,age");
        assert_eq!(lines[1], "Alice,30");
        assert_eq!(lines[2], "Bob,25");
        assert_eq!(lines[3], "Charlie,40");

        // Confirm only one occurrence of the header
        let header_count = lines.iter().filter(|l| **l == "name,age").count();
        assert_eq!(header_count, 1, "header should appear exactly once");
    }

    #[test]
    fn json_chunk_writer_produces_valid_ndjson() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "out.jsonl");

        let mut writer: Box<dyn ChunkWriter> = Box::new(JsonChunkWriter::new(path.clone()));

        let chunk1 = make_chunk(&["Alice"], &[30]);
        let chunk2 = make_chunk(&["Bob"], &[25]);

        writer.write_chunk(&chunk1).unwrap();
        writer.write_chunk(&chunk2).unwrap();
        writer.finalize().unwrap();

        let output = std::fs::read_to_string(path.as_path()).unwrap();
        let non_empty_lines: Vec<&str> = output.lines().filter(|l| !l.is_empty()).collect();

        assert_eq!(
            non_empty_lines.len(),
            2,
            "expected 2 JSON lines, got:\n{output}"
        );
        // Each line should be valid JSON containing the name
        assert!(non_empty_lines[0].contains("Alice"));
        assert!(non_empty_lines[1].contains("Bob"));

        let parsed =
            read_json_to_dataframe(output.as_bytes()).expect("NDJSON output should parse back");
        assert_eq!(parsed.height(), 2);
        assert_eq!(
            parsed.column("name").unwrap().str().unwrap().get(0),
            Some("Alice")
        );
        assert_eq!(
            parsed.column("age").unwrap().i64().unwrap().get(1),
            Some(25)
        );
    }

    #[test]
    fn json_chunk_writer_round_trips_special_characters_semantically() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "special.jsonl");
        let mut writer: Box<dyn ChunkWriter> = Box::new(JsonChunkWriter::new(path.clone()));

        writer.write_chunk(&make_special_character_chunk()).unwrap();
        writer.finalize().unwrap();

        let output = std::fs::read(path.as_path()).unwrap();
        let parsed = read_json_to_dataframe(&output).expect("JSON Lines output should parse back");
        assert_eq!(parsed.height(), 1);
        assert_eq!(
            parsed.column("name").unwrap().str().unwrap().get(0),
            Some("A&B <C> \"D'")
        );
    }

    #[test]
    fn xml_chunk_writer_produces_valid_xml() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "out.xml");

        let mut writer: Box<dyn ChunkWriter> = Box::new(XmlChunkWriter::new(path.clone()));

        let chunk = make_chunk(&["Alice"], &[30]);
        writer.write_chunk(&chunk).unwrap();
        writer.finalize().unwrap();

        let output = std::fs::read_to_string(path.as_path()).unwrap();
        let metadata_offset = output.find("<metadata/>").expect("metadata sentinel");
        let data_offset = output.find("<data>").expect("data section");
        assert!(output.contains("<dataset>"));
        assert!(output.contains("</dataset>"));
        assert!(output.contains("<row>"));
        assert!(output.contains("Alice"));
        assert!(metadata_offset < data_offset);
        assert_eq!(output.matches("<metadata/>").count(), 1);
    }

    #[test]
    // r[verify generated-xml-streaming.schema-compatible-output.scenario.round-trip]
    fn xml_chunk_writer_round_trips_escaped_text_once() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "escaped.xml");

        let mut writer: Box<dyn ChunkWriter> = Box::new(XmlChunkWriter::new(path.clone()));

        writer.write_chunk(&make_special_character_chunk()).unwrap();
        writer.finalize().unwrap();

        let output = std::fs::read_to_string(path.as_path()).unwrap();
        assert!(
            output.contains("A&amp;B &lt;C&gt; &quot;D&apos;"),
            "XML output should escape text exactly once, got:\n{output}"
        );
        assert!(
            !output.contains("&amp;amp;") && !output.contains("&amp;lt;"),
            "XML output must not double-escape text, got:\n{output}"
        );

        let dataframe = read_generated_xml_to_dataframe(&output).unwrap();
        let name_column = dataframe.column("name").unwrap();
        let name = name_column.str().unwrap().get(0).unwrap();
        assert_eq!(name, "A&B <C> \"D'");
    }

    #[test]
    // r[verify generated-xml-streaming.schema-compatible-output.scenario.fail-closed]
    fn xml_chunk_writer_rejects_unsupported_column_names() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "invalid-column.xml");

        let mut writer: Box<dyn ChunkWriter> = Box::new(XmlChunkWriter::new(path.clone()));

        let error = writer
            .write_chunk(&make_invalid_xml_column_chunk())
            .expect_err("unsupported XML column names should fail closed");
        let message = error.to_string();
        assert!(
            message.contains("generated XML column names must be simple element names"),
            "expected XML column-name error, got: {message}"
        );

        assert!(
            !path.as_path().exists(),
            "unsupported XML column names should not create an output artifact"
        );
    }

    #[test]
    fn xml_chunk_writer_finalize_without_chunks_writes_empty_document() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "empty.xml");

        let writer: Box<dyn ChunkWriter> = Box::new(XmlChunkWriter::new(path.clone()));
        writer.finalize().unwrap();

        let output = std::fs::read_to_string(path.as_path()).unwrap();
        assert!(output.contains("<dataset>"));
        assert!(output.contains("<data>"));
        assert!(output.contains("</data>"));
        assert!(output.contains("</dataset>"));
        assert!(!output.contains("<row>"));
    }

    #[test]
    fn parquet_chunk_writer_finalize_without_chunks_fails_closed() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "empty.parquet");

        let writer: Box<dyn ChunkWriter> = Box::new(ParquetChunkWriter::new(path.clone()).unwrap());
        let error = writer
            .finalize()
            .expect_err("empty parquet stream should fail closed");

        let message = error.to_string();
        assert!(
            message.contains("Cannot finalize Parquet stream without any chunks"),
            "expected empty parquet stream error, got: {message}"
        );
        assert!(
            !path.as_path().exists(),
            "empty parquet finalization must not create an output file"
        );
    }
}
