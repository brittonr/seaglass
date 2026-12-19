use super::*;
use crate::executor::output_path_policy::{
    streaming_overwrite_rejection, validate_default_output_path,
};
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::sync::atomic::{AtomicU64, Ordering};

#[path = "xlsx.rs"]
mod xlsx;
use xlsx::XlsxChunkWriter;

static STREAMING_OUTPUT_TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub(super) fn create_chunk_writer(
    format: StreamingSinkFormat,
    output_path: RelativeOutputPath,
    csv_delimiter: u8,
    compression: ConfigParquetCompression,
    limits: StreamingSinkLimits,
    sheet_name: Option<&str>,
) -> Result<Box<dyn ChunkWriter>, ExecutorError> {
    if format != StreamingSinkFormat::Parquet {
        validate_streaming_output_path(&output_path)?;
    }
    match format {
        StreamingSinkFormat::Csv => Ok(Box::new(CsvChunkWriter::new_with_limits(
            output_path,
            csv_delimiter,
            limits.max_estimated_bytes,
        ))),
        StreamingSinkFormat::Parquet => create_staged_parquet_writer(output_path, compression),
        StreamingSinkFormat::Json => Ok(Box::new(JsonChunkWriter::new(output_path))),
        StreamingSinkFormat::Xml => Ok(Box::new(XmlChunkWriter::new(output_path))),
        StreamingSinkFormat::Xlsx => Ok(Box::new(XlsxChunkWriter::new(output_path, sheet_name))),
    }
}
/// Validate a streaming destination, naming streaming when an existing file blocks it.
///
/// The shared policy reason says "existing output requires explicit overwrite policy", and the
/// CLI turns that into "pass --overwrite", which a streaming run refuses at planning.
fn validate_streaming_output_path(
    output_path: &RelativeOutputPath,
) -> Result<std::path::PathBuf, ExecutorError> {
    validate_default_output_path(output_path, STREAMING_SINK_DENY_OVERWRITE)
        .map_err(streaming_overwrite_rejection)
}

pub(super) fn create_staged_parquet_writer(
    output_path: RelativeOutputPath,
    compression: ConfigParquetCompression,
) -> Result<Box<dyn ChunkWriter>, ExecutorError> {
    validate_streaming_output_path(&output_path)?;
    Ok(Box::new(StagedParquetChunkWriter {
        target_path: output_path,
        temp_path: None,
        writer: None,
        sync_file: None,
        schema: None,
        compression: polars_parquet_compression(compression),
    }))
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
) -> Result<(RelativeOutputPath, Box<dyn super::super::io::SinkWrite>), ExecutorError> {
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
        let path = resolve_sink_location(location, true).map_err(|error| {
            super::super::io::SinkError::Metadata {
                location: "authorized sink location".to_string(),
                reason: error.to_string(),
            }
        })?;
        path.try_exists()
            .map_err(|error| super::super::io::SinkError::Metadata {
                location: "authorized sink location".to_string(),
                reason: error.to_string(),
            })
    }

    fn create_staged(
        &self,
        staged: &super::super::io::SinkLocation,
    ) -> Result<Box<dyn super::super::io::SinkWrite>, super::super::io::SinkError> {
        let path = resolve_sink_location(staged, false).map_err(|error| {
            super::super::io::SinkError::Create {
                reason: error.to_string(),
            }
        })?;
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|error| super::super::io::SinkError::Create {
                reason: error.to_string(),
            })?;
        Ok(Box::new(file))
    }

    fn commit(
        &self,
        staged: &super::super::io::SinkLocation,
        target: &super::super::io::SinkLocation,
    ) -> Result<(), super::super::io::SinkError> {
        let staged_path = resolve_sink_location(staged, true).map_err(|error| {
            super::super::io::SinkError::Commit {
                reason: error.to_string(),
            }
        })?;
        let target_path = resolve_sink_location(target, false).map_err(|error| {
            super::super::io::SinkError::Commit {
                reason: error.to_string(),
            }
        })?;
        std::fs::hard_link(&staged_path, &target_path).map_err(|error| {
            super::super::io::SinkError::Commit {
                reason: error.to_string(),
            }
        })?;
        if let Err(error) = std::fs::remove_file(&staged_path) {
            tracing::warn!("Published streaming output, but staging cleanup failed: {error}");
        }
        Ok(())
    }

    fn cleanup(
        &self,
        staged: &super::super::io::SinkLocation,
    ) -> Result<(), super::super::io::SinkError> {
        let path = resolve_sink_location(staged, true).map_err(|error| {
            super::super::io::SinkError::Cleanup {
                reason: error.to_string(),
            }
        })?;
        std::fs::remove_file(path).map_err(|error| super::super::io::SinkError::Cleanup {
            reason: error.to_string(),
        })
    }
}

impl HostStreamingSinkIoAdapter {
    fn create_temp_file(
        &self,
        target: &RelativeOutputPath,
    ) -> Result<(RelativeOutputPath, Box<dyn super::super::io::SinkWrite>), ExecutorError> {
        let temp_path = temporary_streaming_output_path(target)?;
        let file = self.open_temp_file(target, &temp_path)?;
        Ok((temp_path, file))
    }

    fn open_temp_file(
        &self,
        target: &RelativeOutputPath,
        temp_path: &RelativeOutputPath,
    ) -> Result<Box<dyn super::super::io::SinkWrite>, ExecutorError> {
        let facts = lifecycle_facts(target, temp_path);
        let plan: StreamingSinkOpenPlan<'_> = plan_streaming_sink_open(StreamingSinkOpenRequest {
            target_path: target,
            temp_path,
            allow_overwrite: STREAMING_SINK_DENY_OVERWRITE,
            facts,
        })?;
        super::super::io::SinkPort::create_staged(self, &sink_location(plan.temp_path))
            .map_err(sink_executor_error)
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
        if let Err(error) = validate_default_output_path(target, STREAMING_SINK_DENY_OVERWRITE)
            .map_err(streaming_overwrite_rejection)
        {
            self.cleanup_temp_file(temp_path)?;
            return Err(error);
        }
        let facts = lifecycle_facts(target, temp_path);
        let plan = match plan_streaming_sink_commit(StreamingSinkCommitRequest {
            target_path: target,
            temp_path,
            allow_overwrite: STREAMING_SINK_DENY_OVERWRITE,
            facts,
        }) {
            Ok(plan) => plan,
            Err(error) => {
                self.cleanup_temp_file(temp_path)?;
                return Err(error);
            }
        };
        let staged_location = sink_location(plan.temp_path);
        let target_location = sink_location(plan.target_path);
        if let Err(error) =
            super::super::io::SinkPort::commit(self, &staged_location, &target_location)
        {
            self.cleanup_temp_file(plan.temp_path)?;
            return Err(sink_executor_error(error));
        }
        Ok(())
    }

    fn remove_temp_path(&self, temp_path: &RelativeOutputPath) -> Result<(), ExecutorError> {
        super::super::io::SinkPort::cleanup(self, &sink_location(temp_path))
            .map_err(sink_executor_error)
    }
}

impl super::super::io::SinkWrite for File {
    fn sync_all(&self) -> std::io::Result<()> {
        File::sync_all(self)
    }

    fn try_clone(&self) -> std::io::Result<Box<dyn super::super::io::SinkWrite>> {
        File::try_clone(self).map(|file| Box::new(file) as Box<dyn super::super::io::SinkWrite>)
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

fn resolve_sink_location(
    location: &super::super::io::SinkLocation,
    allow_overwrite: bool,
) -> Result<std::path::PathBuf, ExecutorError> {
    let relative = RelativeOutputPath::new(&location.0)?;
    validate_default_output_path(&relative, allow_overwrite)
}

fn path_exists_fact(path: &RelativeOutputPath, context: &str) -> StreamingIoFact<bool> {
    match super::super::io::SinkPort::exists(&HostStreamingSinkIoAdapter, &sink_location(path)) {
        Ok(exists) => StreamingIoFact::known(exists),
        Err(error) => StreamingIoFact::unavailable(format!("{context}: {error}")),
    }
}

fn prepare_buffered_streaming_file(
    mut writer: BufWriter<Box<dyn super::super::io::SinkWrite>>,
    temp_path: &RelativeOutputPath,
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
            cleanup_streaming_temp_file(temp_path)?;
            return Err(error);
        }
    };
    let sync_result = file.sync_all();
    drop(file);
    if let Err(error) = sync_result {
        cleanup_streaming_temp_file(temp_path)?;
        return Err(ExecutorError::IoError(format!(
            "Failed to sync {context} writer: {error}"
        )));
    }
    Ok(())
}

fn finish_buffered_streaming_file(
    writer: BufWriter<Box<dyn super::super::io::SinkWrite>>,
    temp_path: RelativeOutputPath,
    target: &RelativeOutputPath,
    context: &str,
) -> Result<(), ExecutorError> {
    prepare_buffered_streaming_file(writer, &temp_path, context)?;
    commit_streaming_temp_output(&temp_path, target)
}

/// A flushed, synced file stage. Ownership retains cleanup until commit succeeds.
pub(crate) struct PreparedFileOutput {
    target_path: RelativeOutputPath,
    temp_path: Option<RelativeOutputPath>,
}

impl PreparedFileOutput {
    pub(crate) fn staged_path(&self) -> Result<&std::path::Path, ExecutorError> {
        self.temp_path
            .as_ref()
            .map(RelativeOutputPath::as_path)
            .ok_or_else(|| {
                ExecutorError::IoError("Prepared file stage lost its temporary path".to_string())
            })
    }

    pub(crate) fn commit(mut self) -> Result<(), ExecutorError> {
        let staged = self.temp_path.as_ref().ok_or_else(|| {
            ExecutorError::IoError("Prepared file stage lost its temporary path".to_string())
        })?;
        commit_streaming_temp_output(staged, &self.target_path)?;
        self.temp_path.take();
        Ok(())
    }
}

impl Drop for PreparedFileOutput {
    fn drop(&mut self) {
        if let Some(staged) = self.temp_path.as_ref() {
            if let Err(error) = cleanup_streaming_temp_file(staged) {
                tracing::warn!("Failed to remove abandoned streaming output: {error}");
            }
        }
    }
}

fn prepare_staged_streaming_file(
    writer: &mut Option<BufWriter<Box<dyn super::super::io::SinkWrite>>>,
    temp_path: &mut Option<RelativeOutputPath>,
    target: &RelativeOutputPath,
    context: &str,
) -> Result<PreparedFileOutput, ExecutorError> {
    let writer = writer.take().ok_or_else(|| {
        ExecutorError::DataLoading(format!("Cannot prepare {context} stream without chunks"))
    })?;
    let staged = temp_path.as_ref().ok_or_else(|| {
        ExecutorError::IoError(format!(
            "{context} streaming writer lost temporary output identity"
        ))
    })?;
    prepare_buffered_streaming_file(writer, staged, context)?;
    Ok(PreparedFileOutput {
        target_path: target.clone(),
        temp_path: temp_path.take(),
    })
}

/// CSV chunk writer
struct CsvChunkWriter {
    target_path: RelativeOutputPath,
    temp_path: Option<RelativeOutputPath>,
    writer: Option<BufWriter<Box<dyn super::super::io::SinkWrite>>>,
    // Cache original source names before header escaping; value types may vary.
    schema: Option<SchemaRef>,
    delimiter: u8,
    max_estimated_bytes: usize,
    estimated_byte_count: usize,
}

impl CsvChunkWriter {
    fn new_with_limits(
        path: RelativeOutputPath,
        delimiter: u8,
        max_estimated_bytes: usize,
    ) -> Self {
        Self {
            target_path: path,
            temp_path: None,
            writer: None,
            schema: None,
            delimiter,
            max_estimated_bytes,
            estimated_byte_count: 0,
        }
    }

    fn ensure_writer(
        &mut self,
    ) -> Result<&mut BufWriter<Box<dyn super::super::io::SinkWrite>>, ExecutorError> {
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

impl Drop for CsvChunkWriter {
    fn drop(&mut self) {
        if let Err(error) = self.abort_temp_output() {
            tracing::warn!("Failed to remove abandoned CSV streaming output: {error}");
        }
    }
}

impl ChunkWriter for CsvChunkWriter {
    fn write_chunk(&mut self, chunk: &DataFrame) -> Result<(), ExecutorError> {
        if let Some(schema) = &self.schema {
            if !schema
                .iter_names()
                .eq(chunk.columns().iter().map(Column::name))
            {
                return Err(ExecutorError::DataLoading(
                    "CSV streaming chunks must preserve column names and order".to_string(),
                ));
            }
        }
        // The shared policy shallow-clones the frame, escaping the first chunk's
        // header names and formula-leading string cells without mutating the source.
        // CsvWriter then mutably borrows only the output frame.
        let include_header = self.schema.is_none();
        let mut write_chunk =
            seaglass_dataframe_model::csv_formula::apply_csv_formula_policy_with_header(
                chunk,
                seaglass_platform_core::download::payload::CsvFormulaPolicy::Escape,
                include_header,
            )
            .map_err(|error| {
                ExecutorError::DataLoading(format!("Failed to apply CSV formula policy: {error}"))
            })?;
        let next_bytes = self
            .estimated_byte_count
            .saturating_add(write_chunk.estimated_size());
        if next_bytes > self.max_estimated_bytes {
            return Err(ExecutorError::MemoryBudgetExceeded {
                requested_bytes: saturating_usize_to_u64(next_bytes),
                limit_bytes: saturating_usize_to_u64(self.max_estimated_bytes),
            });
        }
        let delimiter = self.delimiter;
        let result = CsvWriter::new(self.ensure_writer()?)
            .include_header(include_header)
            .with_separator(delimiter)
            .finish(&mut write_chunk)
            .map_err(|error| {
                ExecutorError::DataLoading(format!("Failed to write CSV chunk: {error}"))
            });
        if let Err(error) = result {
            self.abort_temp_output()?;
            return Err(error);
        }
        if include_header {
            self.schema = Some(chunk.schema().clone());
        }
        self.estimated_byte_count = next_bytes;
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

    fn prepare(mut self: Box<Self>) -> Result<PreparedFileOutput, ExecutorError> {
        prepare_staged_streaming_file(
            &mut self.writer,
            &mut self.temp_path,
            &self.target_path,
            "CSV",
        )
    }
}

/// Writes admitted Parquet chunks through one staged batched writer.
struct StagedParquetChunkWriter {
    target_path: RelativeOutputPath,
    temp_path: Option<RelativeOutputPath>,
    writer: Option<polars_io::parquet::write::BatchedWriter<Box<dyn super::super::io::SinkWrite>>>,
    sync_file: Option<Box<dyn super::super::io::SinkWrite>>,
    schema: Option<SchemaRef>,
    compression: ParquetCompression,
}

impl StagedParquetChunkWriter {
    fn abort_temp_output(&mut self) -> Result<(), ExecutorError> {
        drop(self.writer.take());
        drop(self.sync_file.take());
        if let Some(temp_path) = self.temp_path.take() {
            cleanup_streaming_temp_file(&temp_path)?;
        }
        Ok(())
    }
}

impl Drop for StagedParquetChunkWriter {
    fn drop(&mut self) {
        if let Err(error) = self.abort_temp_output() {
            tracing::warn!("Failed to remove abandoned Parquet streaming output: {error}");
        }
    }
}

impl ChunkWriter for StagedParquetChunkWriter {
    fn write_chunk(&mut self, chunk: &DataFrame) -> Result<(), ExecutorError> {
        if let Some(schema) = &self.schema {
            if chunk.schema() != schema {
                return Err(ExecutorError::DataLoading(
                    "Parquet streaming chunks must have the same schema".to_string(),
                ));
            }
        } else {
            let (temp_path, file) = create_streaming_temp_file(&self.target_path)?;
            self.temp_path = Some(temp_path);
            let sync_file = match file.try_clone() {
                Ok(sync_file) => sync_file,
                Err(error) => {
                    drop(file);
                    self.abort_temp_output()?;
                    return Err(ExecutorError::from(error));
                }
            };
            self.sync_file = Some(sync_file);
            let result = ParquetWriter::new(file)
                .with_compression(self.compression)
                .batched(chunk.schema())
                .map_err(|error| {
                    ExecutorError::DataLoading(format!("Failed to start Parquet stream: {error}"))
                });
            self.writer = Some(match result {
                Ok(writer) => writer,
                Err(error) => {
                    self.abort_temp_output()?;
                    return Err(error);
                }
            });
            self.schema = Some(chunk.schema().clone());
        }
        let mut aligned = chunk.clone();
        aligned.align_chunks();
        let result = self
            .writer
            .as_mut()
            .expect("writer initialized above")
            .write_batch(&aligned)
            .map_err(|error| {
                ExecutorError::DataLoading(format!("Failed to write Parquet chunk: {error}"))
            });
        if result.is_err() {
            self.abort_temp_output()?;
        }
        result
    }

    fn finalize(self: Box<Self>) -> Result<(), ExecutorError> {
        self.prepare()?.commit()
    }

    fn prepare(mut self: Box<Self>) -> Result<PreparedFileOutput, ExecutorError> {
        let writer = self.writer.take().ok_or_else(|| {
            ExecutorError::DataLoading("Cannot prepare Parquet stream without chunks".to_string())
        })?;
        writer.finish().map_err(|error| {
            ExecutorError::DataLoading(format!("Failed to finish Parquet stream: {error}"))
        })?;
        drop(writer);
        let sync_file = self
            .sync_file
            .take()
            .expect("staged writer owns sync handle");
        sync_file.sync_all().map_err(|error| {
            ExecutorError::IoError(format!("Failed to sync Parquet stream: {error}"))
        })?;
        drop(sync_file);
        Ok(PreparedFileOutput {
            target_path: self.target_path.clone(),
            temp_path: self.temp_path.take(),
        })
    }
}

/// Adapts Polars JSON Lines records into one JSON array without buffering a chunk.
/// JSON string newlines are escaped by the serializer, so only record delimiters
/// are replaced. Keep the row-start flag across partial `Write::write` calls.
struct JsonArrayRowsWriter<'a> {
    writer: &'a mut BufWriter<Box<dyn super::super::io::SinkWrite>>,
    first_row: &'a mut bool,
    at_row_start: bool,
}

impl JsonArrayRowsWriter<'_> {
    fn write_row_part(&mut self, part: &[u8]) -> std::io::Result<()> {
        if part.is_empty() {
            return Ok(());
        }
        if self.at_row_start {
            if !*self.first_row {
                self.writer.write_all(b",")?;
            }
            *self.first_row = false;
            self.at_row_start = false;
        }
        self.writer.write_all(part)
    }
}

impl Write for JsonArrayRowsWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let mut start = 0;
        for (index, byte) in bytes.iter().enumerate() {
            if *byte == b'\n' {
                self.write_row_part(&bytes[start..index])?;
                self.at_row_start = true;
                start = index + 1;
            }
        }
        self.write_row_part(&bytes[start..])?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.writer.flush()
    }
}

/// JSON chunk writer: array document for `.json`, records for `.jsonl`/`.ndjson`.
struct JsonChunkWriter {
    target_path: RelativeOutputPath,
    temp_path: Option<RelativeOutputPath>,
    writer: Option<BufWriter<Box<dyn super::super::io::SinkWrite>>>,
    array_document: bool,
    first_row: bool,
}

impl JsonChunkWriter {
    fn new(path: RelativeOutputPath) -> Self {
        let array_document = !path
            .as_path()
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| {
                extension.eq_ignore_ascii_case("jsonl") || extension.eq_ignore_ascii_case("ndjson")
            });
        Self {
            target_path: path,
            temp_path: None,
            writer: None,
            array_document,
            first_row: true,
        }
    }

    fn ensure_writer(
        &mut self,
    ) -> Result<&mut BufWriter<Box<dyn super::super::io::SinkWrite>>, ExecutorError> {
        if self.writer.is_none() {
            let (temp_path, file) = create_streaming_temp_file(&self.target_path)?;
            let mut writer = BufWriter::new(file);
            self.temp_path = Some(temp_path);
            if self.array_document {
                writer.write_all(b"[").map_err(|error| {
                    ExecutorError::IoError(format!("Failed to start JSON array stream: {error}"))
                })?;
            }
            self.writer = Some(writer);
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

impl Drop for JsonChunkWriter {
    fn drop(&mut self) {
        if let Err(error) = self.abort_temp_output() {
            tracing::warn!("Failed to remove abandoned JSON streaming output: {error}");
        }
    }
}

impl ChunkWriter for JsonChunkWriter {
    fn write_chunk(&mut self, chunk: &DataFrame) -> Result<(), ExecutorError> {
        let result = (|| {
            self.ensure_writer()?;
            let mut aligned = chunk.clone();
            let writer = self.writer.as_mut().ok_or_else(|| {
                ExecutorError::IoError("Failed to initialize JSON streaming writer".to_string())
            })?;
            let result = if self.array_document {
                JsonWriter::new(JsonArrayRowsWriter {
                    writer,
                    first_row: &mut self.first_row,
                    at_row_start: true,
                })
                .with_json_format(JsonFormat::JsonLines)
                .finish(&mut aligned)
            } else {
                JsonWriter::new(writer)
                    .with_json_format(JsonFormat::JsonLines)
                    .finish(&mut aligned)
            };
            result.map_err(|error| {
                ExecutorError::DataLoading(format!("Failed to write JSON chunk: {error}"))
            })
        })();
        if let Err(error) = result {
            self.abort_temp_output()?;
            return Err(error);
        }
        Ok(())
    }

    fn finalize(self: Box<Self>) -> Result<(), ExecutorError> {
        self.prepare()?.commit()
    }

    fn prepare(mut self: Box<Self>) -> Result<PreparedFileOutput, ExecutorError> {
        if self.array_document {
            self.ensure_writer()?.write_all(b"]").map_err(|error| {
                ExecutorError::IoError(format!("Failed to finish JSON array stream: {error}"))
            })?;
        }
        let context = if self.array_document {
            "JSON"
        } else {
            "NDJSON"
        };
        prepare_staged_streaming_file(
            &mut self.writer,
            &mut self.temp_path,
            &self.target_path,
            context,
        )
    }
}

/// Pure: validate that DataFrame columns can be emitted as simple XML elements.
fn validate_xml_column_names(columns: &[Column]) -> Result<(), ExecutorError> {
    if columns.is_empty() {
        return Err(ExecutorError::DataLoading(
            "generated XML dataset has no columns".to_string(),
        ));
    }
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
    writer: Option<Writer<BufWriter<Box<dyn super::super::io::SinkWrite>>>>,
    header_written: bool,
}

impl XmlChunkWriter {
    fn new(path: RelativeOutputPath) -> Self {
        Self {
            target_path: path,
            temp_path: None,
            writer: None,
            header_written: false,
        }
    }

    fn ensure_writer(
        &mut self,
    ) -> Result<&mut Writer<BufWriter<Box<dyn super::super::io::SinkWrite>>>, ExecutorError> {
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

    fn write_header(&mut self, columns: &[Column]) -> Result<(), ExecutorError> {
        let writer = self.ensure_writer()?;
        writer
            .write_event(Event::Start(BytesStart::new("dataset")))
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write XML start: {e}")))?;

        // r[impl generated-xml-streaming.schema-compatible-output]
        seaglass_data_io::xml::write_generated_xml_metadata(
            writer,
            columns.iter().map(|column| column.name().as_str()),
            None,
        )
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write metadata: {e}")))?;

        writer
            .write_event(Event::Start(BytesStart::new("data")))
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write data start: {e}")))?;

        self.header_written = true;
        Ok(())
    }

    fn write_rows(&mut self, chunk: &DataFrame) -> Result<(), ExecutorError> {
        debug_assert_eq!(chunk.columns().len(), chunk.width());
        debug_assert!(chunk.height() == 0 || chunk.width() > 0);
        let columns = chunk.columns();
        validate_xml_column_names(columns)?;
        if !self.header_written {
            self.write_header(columns)?;
        }

        let writer = self.ensure_writer()?;
        for row_index in 0..chunk.height() {
            writer
                .write_event(Event::Start(BytesStart::new("row")))
                .map_err(|e| {
                    ExecutorError::DataLoading(format!("Failed to write row start: {e}"))
                })?;

            for column in columns {
                let value = column.get(row_index).map_err(|error| {
                    ExecutorError::DataLoading(format!("Failed to get cell value: {error}"))
                })?;
                let text = seaglass_data_io::xml::format_generated_xml_value(&value);
                write_xml_cell(writer, column.name().as_str(), text.as_deref())?;
            }

            writer
                .write_event(Event::End(BytesEnd::new("row")))
                .map_err(|e| ExecutorError::DataLoading(format!("Failed to write row end: {e}")))?;
        }
        Ok(())
    }

    fn write_footer(&mut self) -> Result<(), ExecutorError> {
        if !self.header_written {
            return Err(ExecutorError::DataLoading(
                "Cannot finalize XML without a chunk schema".to_string(),
            ));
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

impl Drop for XmlChunkWriter {
    fn drop(&mut self) {
        if let Err(error) = self.abort_temp_output() {
            tracing::warn!("Failed to remove abandoned XML streaming output: {error}");
        }
    }
}

fn write_xml_cell(
    writer: &mut Writer<BufWriter<Box<dyn super::super::io::SinkWrite>>>,
    column_name: &str,
    cell: Option<&str>,
) -> Result<(), ExecutorError> {
    match cell {
        None => {
            let mut elem = BytesStart::new(column_name);
            elem.push_attribute(("null", "true"));
            writer.write_event(Event::Empty(elem)).map_err(|e| {
                ExecutorError::DataLoading(format!("Failed to write null value: {e}"))
            })?;
        }
        Some(value_str) => {
            writer
                .write_event(Event::Start(BytesStart::new(column_name)))
                .map_err(|e| {
                    ExecutorError::DataLoading(format!("Failed to write column start: {e}"))
                })?;

            seaglass_data_io::xml::write_generated_xml_text(writer, value_str)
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
        if let Err(error) = self.write_rows(chunk) {
            self.abort_temp_output()?;
            return Err(error);
        }

        Ok(())
    }

    fn finalize(self: Box<Self>) -> Result<(), ExecutorError> {
        self.prepare()?.commit()
    }

    fn prepare(mut self: Box<Self>) -> Result<PreparedFileOutput, ExecutorError> {
        self.write_footer()?;
        let writer = self.writer.take().ok_or_else(|| {
            ExecutorError::IoError("XML streaming writer lost buffered writer".to_string())
        })?;
        let mut buffered = Some(writer.into_inner());
        prepare_staged_streaming_file(&mut buffered, &mut self.temp_path, &self.target_path, "XML")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_data_io::json::read_json_to_dataframe;
    use seaglass_data_io::xml::read_generated_xml_to_dataframe;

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
        const UNSUPPORTED_FORMATS: [(&str, &str); 4] = [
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
    fn excel_sink_rejects_legacy_extension_without_creating_artifacts() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "legacy.xls");
        let result = StreamingWriter::new(path.clone(), "excel");
        assert!(
            matches!(result, Err(ExecutorError::UnsupportedFormat(message))
            if message.contains(".xlsx"))
        );
        assert_eq!(
            std::fs::read_dir(dir.path())
                .expect("output directory")
                .count(),
            0
        );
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
            message.contains("cannot replace an existing output"),
            "expected the streaming overwrite refusal, got: {message}"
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
    fn streaming_writer_policy_failure_is_terminal_for_every_format() {
        let chunk = make_chunk(&["Alice"], &[30]);
        let empty = chunk.head(Some(0));
        for (format, extension) in [
            ("csv", "csv"),
            ("parquet", "parquet"),
            ("json", "json"),
            ("json", "jsonl"),
            ("json", "ndjson"),
            ("xml", "xml"),
            ("xlsx", "xlsx"),
        ] {
            for prefix in [false, true] {
                for prepare in [false, true] {
                    let dir = test_temp_dir();
                    let path = relative_output_path(&dir, &format!("failed.{extension}"));
                    let limits = StreamingSinkLimits {
                        max_rows: usize::from(prefix),
                        ..StreamingSinkLimits::default()
                    };
                    let mut writer = StreamingWriter::new_with_limits(path.clone(), format, limits)
                        .expect("streaming writer");
                    if prefix {
                        writer.write_chunk(&chunk).expect("accepted prefix");
                    }
                    assert!(matches!(
                        writer.write_chunk(&chunk),
                        Err(ExecutorError::OutputRowLimitExceeded { .. })
                    ));
                    assert!(
                        matches!(
                            writer.write_chunk(&empty),
                            Err(ExecutorError::DataLoading(_))
                        ),
                        "{extension}: an empty chunk must not revive a failed writer"
                    );
                    let completion = if prepare {
                        writer.prepare_source_bounded().map(|_| ())
                    } else {
                        writer.finalize()
                    };
                    assert!(
                        matches!(completion, Err(ExecutorError::DataLoading(_))),
                        "{extension}: failed streams must not prepare or publish output"
                    );
                    assert!(!path.as_path().exists());
                    assert_eq!(
                        std::fs::read_dir(dir.path())
                            .expect("scratch directory")
                            .count(),
                        0,
                        "{extension}: failed streams must clean staged artifacts"
                    );
                }
            }
        }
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
    fn xlsx_streams_multiple_chunks_to_one_committed_workbook() {
        use calamine::Reader;
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "streamed.xlsx");
        let mut writer = StreamingWriter::new(path.clone(), "xlsx").expect("XLSX writer");
        writer
            .write_chunk(&make_chunk(&["Alice", "Bob"], &[30, 25]))
            .expect("first rows");
        writer
            .write_chunk(&make_chunk(&["Charlie"], &[40]))
            .expect("subsequent rows");
        assert!(
            !path.as_path().exists(),
            "staged chunks must not publish early"
        );
        writer.finalize().expect("publish workbook");

        let mut workbook = calamine::open_workbook_auto(path.as_path()).expect("valid XLSX");
        let rows: Vec<Vec<String>> = workbook
            .worksheet_range("Sheet1")
            .expect("worksheet")
            .rows()
            .map(|row| row.iter().map(ToString::to_string).collect())
            .collect();
        assert_eq!(
            rows,
            [
                ["name", "age"].map(str::to_string).to_vec(),
                ["Alice", "30"].map(str::to_string).to_vec(),
                ["Bob", "25"].map(str::to_string).to_vec(),
                ["Charlie", "40"].map(str::to_string).to_vec(),
            ]
        );
        assert_eq!(
            std::fs::read_dir(dir.path())
                .expect("output directory")
                .count(),
            1
        );
    }

    #[test]
    fn xlsx_streaming_sink_names_the_worksheet_from_io_options() {
        use calamine::Reader;
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "named.xlsx");
        let mut writer = StreamingWriter::new_native_with_io_options(
            path.clone(),
            "xlsx",
            StreamingSinkLimits::default(),
            b',',
            ConfigParquetCompression::Snappy,
            Some("Report"),
        )
        .expect("XLSX writer");
        writer
            .write_chunk(&make_chunk(&["Alice"], &[30]))
            .expect("rows");
        writer.finalize().expect("publish workbook");

        let mut workbook = calamine::open_workbook_auto(path.as_path()).expect("valid XLSX");
        assert_eq!(workbook.sheet_names(), vec!["Report".to_string()]);
        assert!(workbook.worksheet_range("Report").is_ok());

        // An invalid name fails at the first chunk instead of publishing a default sheet.
        let invalid_path = relative_output_path(&dir, "invalid.xlsx");
        let mut writer = StreamingWriter::new_native_with_io_options(
            invalid_path.clone(),
            "xlsx",
            StreamingSinkLimits::default(),
            b',',
            ConfigParquetCompression::Snappy,
            Some("bad[name]"),
        )
        .expect("XLSX writer");
        let error = writer
            .write_chunk(&make_chunk(&["Alice"], &[30]))
            .expect_err("invalid sheet name is refused");
        assert!(
            error.to_string().contains("Invalid Excel sheet name"),
            "{error}"
        );
        assert!(!invalid_path.as_path().exists());
    }

    #[test]
    fn xlsx_streams_dates_as_typed_cells_and_unrepresentable_dates_as_text() {
        use calamine::{Data, Reader};
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "dated.xlsx");
        let days = Series::new("when".into(), [Some(19_727_i32), Some(-25_568), None])
            .cast(&DataType::Date)
            .expect("date column");
        let instants = Series::new("at".into(), [Some(1_704_450_600_000_000_i64), None, None])
            .cast(&DataType::Datetime(TimeUnit::Microseconds, None))
            .expect("datetime column");
        let clock = Series::new("clock".into(), [Some(34_200_000_000_000_i64), None, None])
            .cast(&DataType::Time)
            .expect("time column");
        let chunk = DataFrame::new(3, vec![days.into(), instants.into(), clock.into()])
            .expect("dated chunk");
        let mut writer = StreamingWriter::new(path.clone(), "xlsx").expect("XLSX writer");

        writer.write_chunk(&chunk).expect("dates are exact cells");
        writer.finalize().expect("publish workbook");

        let mut workbook = calamine::open_workbook_auto(path.as_path()).expect("valid XLSX");
        let range = workbook.worksheet_range("Sheet1").expect("worksheet");
        let serial = |cell: Option<&Data>| match cell {
            Some(Data::DateTime(value)) => Some(value.as_f64()),
            _ => None,
        };
        assert_eq!(serial(range.get((1, 0))), Some(45_296.0));
        assert_eq!(serial(range.get((1, 1))), Some(45_296.0 + 0.4375));
        assert_eq!(serial(range.get((1, 2))), Some(34_200.0 / 86_400.0));
        assert_eq!(
            range.get((2, 0)),
            Some(&Data::String("1899-12-31".to_string())),
            "a date before Excel's calendar reads as text, not as a day count"
        );
    }

    #[test]
    fn streaming_writer_backend_failure_is_terminal() {
        let chunk = make_chunk(&["Alice"], &[30]);
        let invalid = make_invalid_xml_column_chunk();
        for format in ["parquet", "xml", "xlsx"] {
            for prepare in [false, true] {
                let dir = test_temp_dir();
                let path = relative_output_path(&dir, &format!("schema-change.{format}"));
                let mut writer =
                    StreamingWriter::new(path.clone(), format).expect("streaming writer");
                writer.write_chunk(&chunk).expect("accepted prefix");
                assert!(matches!(
                    writer.write_chunk(&invalid),
                    Err(ExecutorError::DataLoading(_))
                ));
                assert!(
                    matches!(
                        writer.write_chunk(&chunk),
                        Err(ExecutorError::DataLoading(_))
                    ),
                    "{format}: a valid chunk must not revive a failed writer"
                );
                let completion = if prepare {
                    writer.prepare_source_bounded().map(|_| ())
                } else {
                    writer.finalize()
                };
                assert!(
                    matches!(completion, Err(ExecutorError::DataLoading(_))),
                    "{format}: backend errors must prevent preparation and publication"
                );
                assert!(!path.as_path().exists());
                assert_eq!(
                    std::fs::read_dir(dir.path())
                        .expect("scratch directory")
                        .count(),
                    0,
                    "{format}: failed streams must clean staged artifacts"
                );
            }
        }
    }

    #[test]
    fn xlsx_rejects_sheet_row_limit_before_stage_creation() {
        let chunk = make_chunk(&["Alice", "Bob"], &[30, 25]);
        let mut limits = StreamingSinkLimits::default();
        limits.max_rows = usize::MAX;
        let error = validate_streaming_sink_chunk(StreamingSinkChunkPolicyRequest {
            format: StreamingSinkFormat::Xlsx,
            limits,
            state: StreamingSinkState {
                row_count: 1_048_574,
                ..StreamingSinkState::default()
            },
            shape: StreamingSinkShape::from_dataframe(&chunk),
        })
        .expect_err("XLSX cannot address more than 1,048,575 data rows");
        assert!(
            matches!(error, ExecutorError::Configuration(message) if message.contains("worksheet exceeds"))
        );
    }

    #[test]
    fn native_sink_stage_is_exclusive_and_writes_incrementally() {
        use super::super::super::io::SinkPort;
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "stage.streaming-tmp");
        let location = sink_location(&path);
        let adapter = HostStreamingSinkIoAdapter;
        let mut stage = adapter
            .create_staged(&location)
            .expect("create exclusive stage");
        stage.write_all(b"first").expect("write stage");
        stage.write_all(b"-second").expect("append stage");
        assert!(matches!(
            adapter.create_staged(&location),
            Err(super::super::super::io::SinkError::Create { .. })
        ));
        stage.sync_all().expect("sync stage");
        drop(stage);
        assert_eq!(
            std::fs::read(path.as_path()).expect("stage bytes"),
            b"first-second"
        );
        adapter.cleanup(&location).expect("cleanup stage");
        assert!(!path.as_path().exists());
    }

    #[test]
    fn host_adapter_rejects_existing_stage_without_touching_it_or_destination() {
        let dir = test_temp_dir();
        let target = relative_output_path(&dir, "collided.csv");
        let temp = relative_output_path(&dir, "collided.csv.streaming-tmp");
        std::fs::write(temp.as_path(), b"another writer's stage").expect("seed existing stage");
        let adapter = HostStreamingSinkIoAdapter;

        let error = adapter
            .open_temp_file(&target, &temp)
            .err()
            .expect("existing stage must reject open");
        assert!(
            matches!(error, ExecutorError::OutputPathRejected { path, reason }
            if path == temp.as_path() && reason.contains("already exists"))
        );
        assert_eq!(
            std::fs::read(temp.as_path()).expect("stage survives rejected open"),
            b"another writer's stage"
        );
        assert!(
            !target.as_path().exists(),
            "rejected open must not publish output"
        );

        std::fs::write(target.as_path(), b"original destination")
            .expect("seed existing destination");
        let error = adapter
            .open_temp_file(&target, &temp)
            .err()
            .expect("existing stage and destination must reject open");
        assert!(
            matches!(error, ExecutorError::OutputPathRejected { path, .. }
            if path == temp.as_path())
        );
        assert_eq!(
            std::fs::read(temp.as_path()).expect("stage remains intact"),
            b"another writer's stage"
        );
        assert_eq!(
            std::fs::read(target.as_path()).expect("destination remains intact"),
            b"original destination"
        );
    }

    #[test]
    fn native_sink_rejects_unapproved_stage_identity() {
        use super::super::super::io::{SinkError, SinkLocation, SinkPort};
        let adapter = HostStreamingSinkIoAdapter;
        let escaped = SinkLocation("../outside.streaming-tmp".to_string());
        assert!(matches!(
            adapter.create_staged(&escaped),
            Err(SinkError::Create { .. })
        ));
        assert!(matches!(
            adapter.exists(&escaped),
            Err(SinkError::Metadata { .. })
        ));
        assert!(matches!(
            adapter.cleanup(&escaped),
            Err(SinkError::Cleanup { .. })
        ));
    }

    #[test]
    fn short_stage_write_aborts_without_publishing_or_leaving_temp() {
        struct ShortStage(Box<dyn super::super::super::io::SinkWrite>);
        impl Write for ShortStage {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Ok(0)
            }
            fn flush(&mut self) -> std::io::Result<()> {
                self.0.flush()
            }
        }
        impl super::super::super::io::SinkWrite for ShortStage {
            fn sync_all(&self) -> std::io::Result<()> {
                self.0.sync_all()
            }
            fn try_clone(&self) -> std::io::Result<Box<dyn super::super::super::io::SinkWrite>> {
                self.0.try_clone().map(|clone| Box::new(Self(clone)) as _)
            }
        }
        let dir = test_temp_dir();
        let target = relative_output_path(&dir, "short-write.csv");
        let (temp, stage) = create_streaming_temp_file(&target).expect("native stage");
        let mut buffered = BufWriter::new(
            Box::new(ShortStage(stage)) as Box<dyn super::super::super::io::SinkWrite>
        );
        buffered.write_all(b"partial").expect("buffer one write");
        let error = prepare_buffered_streaming_file(buffered, &temp, "CSV")
            .expect_err("short write must prevent publication");
        assert!(matches!(error, ExecutorError::IoError(message) if message.contains("flush")));
        assert!(!target.as_path().exists());
        assert!(!temp.as_path().exists());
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
    fn streaming_writer_escapes_formula_cells_in_every_csv_chunk() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "formula.csv");
        let first = make_chunk(&["=SUM(1,2)", "normal"], &[-3, 4]);
        let later = make_chunk(&["\t+SUM(3,4)", "\r@lookup", "-danger"], &[-5, 6, 7]);
        let mut writer = StreamingWriter::new(path.clone(), "csv").expect("CSV writer");
        writer.write_chunk(&first).expect("first chunk");
        writer.write_chunk(&later).expect("later chunk");
        assert!(
            !path.as_path().exists(),
            "staged output must not publish before finalize"
        );
        writer.finalize().expect("publish CSV");

        let rows = csv::Reader::from_path(path.as_path())
            .expect("CSV reader")
            .records()
            .map(|row| {
                row.expect("valid CSV")
                    .iter()
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        assert_eq!(
            rows,
            vec![
                vec!["'=SUM(1,2)", "-3"],
                vec!["normal", "4"],
                vec!["'\t+SUM(3,4)", "-5"],
                vec!["'\r@lookup", "6"],
                vec!["'-danger", "7"],
            ]
        );
        assert_eq!(
            first
                .column("name")
                .expect("source name")
                .str()
                .expect("string")
                .get(0),
            Some("=SUM(1,2)"),
            "writing must not mutate source frames",
        );
        assert_eq!(
            later
                .column("name")
                .expect("source name")
                .str()
                .expect("string")
                .get(0),
            Some("\t+SUM(3,4)"),
        );
    }

    #[test]
    fn csv_escaped_growth_respects_streaming_budget_and_cannot_publish_partial_output() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "budget.csv");
        let first = make_chunk(&["benign"], &[1]);
        let later = make_chunk(&["=x"], &[2]);
        let original_bytes = first.estimated_size() + later.estimated_size();
        let escaped_later = seaglass_dataframe_model::csv_formula::apply_csv_formula_policy(
            &later,
            seaglass_platform_core::download::payload::CsvFormulaPolicy::Escape,
        )
        .expect("formula policy should produce escaped data");
        assert!(escaped_later.estimated_size() > later.estimated_size());
        let limits = StreamingSinkLimits {
            max_estimated_bytes: original_bytes,
            ..StreamingSinkLimits::default()
        };
        let mut writer =
            StreamingWriter::new_with_limits(path.clone(), "csv", limits).expect("CSV writer");
        writer.write_chunk(&first).expect("first chunk");
        assert!(matches!(
            writer.write_chunk(&later),
            Err(ExecutorError::MemoryBudgetExceeded { .. }),
        ));
        assert!(
            writer.finalize().is_err(),
            "failed stream must never publish earlier chunks"
        );
        assert!(
            !path.as_path().exists(),
            "failed CSV must not publish an artifact"
        );
        assert_eq!(
            std::fs::read_dir(dir.path())
                .expect("scratch directory")
                .count(),
            0
        );
    }

    #[test]
    fn csv_column_identity_changes_cannot_publish_output() {
        let first = make_chunk(&["Alice"], &[30]);
        let later = make_chunk(&["Bob"], &[25]);
        let mut renamed = later.clone();
        renamed
            .rename("name", "person".into())
            .expect("rename column");
        let invalid_chunks = [
            (
                "reordered",
                later.select(["age", "name"]).expect("reordered columns"),
            ),
            ("renamed", renamed),
            ("removed", later.select(["name"]).expect("removed column")),
            (
                "added",
                df! { "name" => ["Bob"], "age" => [25], "extra" => [true] }.unwrap(),
            ),
        ];
        for (case, invalid) in &invalid_chunks {
            for initial_empty in [false, true] {
                for prepare in [false, true] {
                    let dir = test_temp_dir();
                    let path = relative_output_path(&dir, "schema-change.csv");
                    let mut writer = StreamingWriter::new(path.clone(), "csv").expect("CSV writer");
                    let prefix = if initial_empty {
                        first.head(Some(0))
                    } else {
                        first.clone()
                    };
                    writer.write_chunk(&prefix).expect("accepted prefix");
                    assert!(
                        matches!(
                            writer.write_chunk(invalid),
                            Err(ExecutorError::DataLoading(_))
                        ),
                        "{case}: changed column identity must reject"
                    );
                    assert!(matches!(
                        writer.write_chunk(&later),
                        Err(ExecutorError::DataLoading(_))
                    ));
                    let completion = if prepare {
                        writer.prepare_source_bounded().map(|_| ())
                    } else {
                        writer.finalize()
                    };
                    assert!(
                        matches!(completion, Err(ExecutorError::DataLoading(_))),
                        "{case}: incompatible columns must prevent preparation and publication"
                    );
                    assert!(!path.as_path().exists());
                    assert_eq!(
                        std::fs::read_dir(dir.path())
                            .expect("scratch directory")
                            .count(),
                        0,
                        "{case}: failed streams must clean staged output"
                    );
                }
            }
        }
    }

    #[test]
    fn csv_chunk_writer_emits_exactly_one_header() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "out.csv");

        let mut writer: Box<dyn ChunkWriter> = Box::new(CsvChunkWriter::new_with_limits(
            path.clone(),
            b',',
            StreamingSinkLimits::default().max_estimated_bytes,
        ));

        let mut chunk1 = make_chunk(&["Alice", "Bob"], &[30, 25]);
        let mut chunk2 = df! { "name" => ["Charlie"], "age" => [40.5_f64] }.unwrap();
        chunk1
            .rename("name", "=name".into())
            .expect("rename source");
        chunk2
            .rename("name", "=name".into())
            .expect("rename source");

        writer.write_chunk(&chunk1.head(Some(0))).unwrap();
        writer.write_chunk(&chunk1).unwrap();
        writer.write_chunk(&chunk1.head(Some(0))).unwrap();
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
        assert_eq!(lines[0], "'=name,age");
        assert_eq!(lines[1], "Alice,30");
        assert_eq!(lines[2], "Bob,25");
        assert_eq!(lines[3], "Charlie,40.5");

        // Confirm only one occurrence of the header
        let header_count = lines.iter().filter(|l| **l == "'=name,age").count();
        assert_eq!(header_count, 1, "header should appear exactly once");
        assert_eq!(chunk1.get_column_names()[0].as_str(), "=name");
    }

    #[test]
    fn parquet_streaming_writer_preserves_rows_and_selected_footer_codec() {
        use polars::prelude::{ParquetReader, SerReader};
        use polars_parquet::parquet::compression::Compression;
        use polars_parquet::parquet::read::read_metadata;

        let dir = test_temp_dir();
        for (codec, footer_codec, name) in [
            (
                ConfigParquetCompression::Snappy,
                Compression::Snappy,
                "snappy.parquet",
            ),
            (
                ConfigParquetCompression::Uncompressed,
                Compression::Uncompressed,
                "plain.parquet",
            ),
        ] {
            let path = relative_output_path(&dir, name);
            let mut writer = create_chunk_writer(
                StreamingSinkFormat::Parquet,
                path.clone(),
                b',',
                codec,
                StreamingSinkLimits::default(),
                None,
            )
            .expect("Parquet streaming writer");
            writer
                .write_chunk(&make_chunk(&["Alice", "Bob"], &[30, 25]))
                .unwrap();
            writer
                .write_chunk(&make_chunk(&["Charlie"], &[40]))
                .unwrap();
            writer.finalize().expect("publish staged Parquet stream");

            let footer = read_metadata(&mut File::open(path.as_path()).unwrap()).unwrap();
            assert_eq!(footer.row_groups.len(), 2);
            assert_eq!(footer.num_rows, 3);
            for group in &footer.row_groups {
                for column in group.parquet_columns() {
                    assert_eq!(column.compression(), footer_codec);
                }
            }
            let output = ParquetReader::new(File::open(path.as_path()).unwrap())
                .finish()
                .unwrap();
            assert_eq!(
                (0..output.height())
                    .map(|index| output.column("name").unwrap().str().unwrap().get(index))
                    .collect::<Vec<_>>(),
                vec![Some("Alice"), Some("Bob"), Some("Charlie")]
            );
            assert_eq!(
                output
                    .column("age")
                    .unwrap()
                    .i32()
                    .unwrap()
                    .into_no_null_iter()
                    .collect::<Vec<_>>(),
                vec![30, 25, 40]
            );
        }
    }

    #[test]
    fn json_array_chunk_writer_keeps_separators_across_empty_chunks_and_stages_until_commit() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "array.json");
        let mut writer = StreamingWriter::new(path.clone(), "json").expect("JSON writer");
        writer
            .write_chunk(&make_chunk(&["Alice\nnext"], &[30]))
            .unwrap();
        writer.write_chunk(&make_chunk(&[], &[])).unwrap();
        writer.write_chunk(&make_chunk(&["Bob"], &[25])).unwrap();
        assert!(
            !path.as_path().exists(),
            "array must not publish before commit"
        );

        let prepared = writer
            .prepare_source_bounded()
            .expect("finish JSON array stage");
        let staged_bytes = std::fs::read(prepared.staged_path().unwrap()).unwrap();
        let rows: Vec<serde_json::Value> =
            serde_json::from_slice(&staged_bytes).expect("staged JSON must be one array");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["name"].as_str(), Some("Alice\nnext"));
        assert_eq!(rows[1]["name"].as_str(), Some("Bob"));
        assert!(
            !path.as_path().exists(),
            "prepared array must remain staged"
        );
        prepared.commit().expect("publish JSON array");
        let bytes = std::fs::read(path.as_path()).unwrap();
        assert_eq!(bytes, staged_bytes);
        let parsed = read_json_to_dataframe(&bytes).expect("JSON array should read back");
        assert_eq!(parsed.height(), 2);
        assert_eq!(
            parsed.column("name").unwrap().str().unwrap().get(0),
            Some("Alice\nnext")
        );
        assert_eq!(
            parsed.column("age").unwrap().i64().unwrap().get(1),
            Some(25)
        );
    }

    #[test]
    fn json_array_writer_without_chunks_publishes_empty_array() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "empty.json");
        Box::new(JsonChunkWriter::new(path.clone()))
            .finalize()
            .expect("publish empty array");
        assert_eq!(std::fs::read(path.as_path()).unwrap(), b"[]");
    }

    #[test]
    fn json_lines_without_chunks_fails_instead_of_claiming_unpublished_output() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "empty.jsonl");
        let error = Box::new(JsonChunkWriter::new(path.clone()))
            .finalize()
            .expect_err("a JSON Lines stream without chunks cannot publish");
        assert!(error.to_string().contains("without chunks"));
        assert!(!path.as_path().exists());
    }

    #[test]
    fn prepared_json_array_commit_rejects_new_destination_and_cleans_stage() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "race.json");
        let mut writer = StreamingWriter::new(path.clone(), "json").expect("JSON writer");
        writer.write_chunk(&make_chunk(&["Alice"], &[30])).unwrap();
        let prepared = writer.prepare_source_bounded().expect("finish JSON stage");
        let staged_path = prepared.staged_path().unwrap().to_path_buf();
        std::fs::write(path.as_path(), b"sentinel").unwrap();
        let error = prepared
            .commit()
            .expect_err("concurrent destination must reject commit");
        assert!(matches!(error, ExecutorError::OutputPathRejected { .. }));
        assert_eq!(std::fs::read(path.as_path()).unwrap(), b"sentinel");
        assert!(
            !staged_path.exists(),
            "failed commit must remove JSON stage"
        );
    }

    #[test]
    fn json_chunk_writer_produces_valid_ndjson() {
        let dir = test_temp_dir();
        for extension in ["jsonl", "ndjson"] {
            let path = relative_output_path(&dir, &format!("out.{extension}"));
            let mut writer = StreamingWriter::new(path.clone(), "json").expect("JSON Lines writer");
            writer.write_chunk(&make_chunk(&["Alice"], &[30])).unwrap();
            writer.write_chunk(&make_chunk(&[], &[])).unwrap();
            writer.write_chunk(&make_chunk(&["Bob"], &[25])).unwrap();
            writer.finalize().unwrap();

            let bytes = std::fs::read(path.as_path()).unwrap();
            assert!(
                bytes.ends_with(b"\n"),
                "{extension} rows must be newline-terminated"
            );
            let rows = bytes
                .split(|byte| *byte == b'\n')
                .filter(|row| !row.is_empty())
                .map(serde_json::from_slice::<serde_json::Value>)
                .collect::<Result<Vec<_>, _>>()
                .expect("every JSON Lines row must be a JSON object");
            assert_eq!(rows.len(), 2, "{extension} must retain both chunks' rows");
            assert_eq!(rows[0]["name"].as_str(), Some("Alice"));
            assert_eq!(rows[1]["name"].as_str(), Some("Bob"));
            let parsed = read_json_to_dataframe(&bytes).expect("JSON Lines should read back");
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
    fn xml_streaming_preserves_scalar_and_nullable_values() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "out.xml");

        let scalar_text = "owned scalar <&\"'>\r\nwith long Unicode content Ω";
        let mut chunk = df! {
            "nullable" => [Some(""), None, Some("tail")],
            "signed" => [i64::MIN, 0, i64::MAX],
            "unsigned" => [0_u64, 1, u64::MAX],
            "flag" => [true, false, true],
            "decimal" => [0.5_f64, f64::NAN, f64::INFINITY],
        }
        .unwrap();
        chunk
            .with_column(Column::new_scalar(
                "scalar".into(),
                Scalar::new(DataType::String, AnyValue::StringOwned(scalar_text.into())),
                chunk.height(),
            ))
            .unwrap();
        let mut writer = StreamingWriter::new(path.clone(), "xml").expect("XML writer");
        writer.write_chunk(&chunk.head(Some(0))).unwrap();
        writer.write_chunk(&chunk.head(Some(1))).unwrap();
        writer.write_chunk(&chunk.slice(1, 2)).unwrap();
        writer.finalize().unwrap();

        let output = std::fs::read_to_string(path.as_path()).unwrap();
        let restored = read_generated_xml_to_dataframe(&output).expect("XML consumer");
        assert_eq!(restored.shape(), chunk.shape());
        let expected = [
            ("nullable", [Some(""), None, Some("tail")]),
            (
                "signed",
                [
                    Some("-9223372036854775808"),
                    Some("0"),
                    Some("9223372036854775807"),
                ],
            ),
            (
                "unsigned",
                [Some("0"), Some("1"), Some("18446744073709551615")],
            ),
            ("flag", [Some("true"), Some("false"), Some("true")]),
            ("decimal", [Some("0.5"), Some("NaN"), Some("inf")]),
            ("scalar", [Some(scalar_text); 3]),
        ];
        for (name, expected) in expected {
            let actual = restored.column(name).unwrap().str().unwrap();
            assert_eq!(actual.iter().collect::<Vec<_>>(), expected, "{name}");
        }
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
    fn xml_streaming_preserves_carriage_returns_and_nullable_cells() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "text.xml");
        let original = "line\r\nnext\rlast\t\n<&\"'> literal &#13; \u{85}\u{2028}\u{fdd0}\u{1fffe}";
        let chunk = df! { "name" => [Some(original), None, Some("")] }.unwrap();
        let mut writer = StreamingWriter::new(path.clone(), "xml").expect("XML writer");
        writer.write_chunk(&chunk.head(Some(1))).unwrap();
        writer.write_chunk(&chunk.head(Some(0))).unwrap();
        writer.write_chunk(&chunk.slice(1, 2)).unwrap();
        writer.finalize().expect("publish XML");

        let output = std::fs::read_to_string(path.as_path()).expect("XML output");
        let restored = read_generated_xml_to_dataframe(&output).expect("read generated XML");
        let names = restored.column("name").unwrap().str().unwrap();
        assert_eq!(restored.height(), 3);
        assert_eq!(names.get(0), Some(original));
        assert_eq!(names.get(1), None);
        assert_eq!(names.get(2), Some(""));
    }

    #[test]
    fn xml_streaming_rejects_forbidden_text_without_publication() {
        let prefix = df! { "name" => ["safe"] }.unwrap();
        for text in ["bad\0value", "bad\u{fffe}value"] {
            let invalid = df! { "name" => [text] }.unwrap();
            for has_prefix in [false, true] {
                for prepare in [false, true] {
                    let dir = test_temp_dir();
                    let path = relative_output_path(&dir, "invalid-text.xml");
                    let mut writer = StreamingWriter::new(path.clone(), "xml").expect("XML writer");
                    if has_prefix {
                        writer.write_chunk(&prefix).expect("accepted prefix");
                    }
                    assert!(matches!(
                        writer.write_chunk(&invalid),
                        Err(ExecutorError::DataLoading(_))
                    ));
                    assert!(matches!(
                        writer.write_chunk(&prefix),
                        Err(ExecutorError::DataLoading(_))
                    ));
                    let completion = if prepare {
                        writer.prepare_source_bounded().map(|_| ())
                    } else {
                        writer.finalize()
                    };
                    assert!(matches!(completion, Err(ExecutorError::DataLoading(_))));
                    assert!(!path.as_path().exists());
                    assert_eq!(
                        std::fs::read_dir(dir.path())
                            .expect("scratch directory")
                            .count(),
                        0,
                        "failed XML streams must clean staged output"
                    );
                }
            }
        }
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
    fn xml_streaming_preserves_zero_row_columns_in_order() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "empty.xml");
        let empty = df! {
            "zeta" => Vec::<String>::new(),
            "metadata" => Vec::<String>::new(),
            "alpha" => Vec::<i64>::new(),
        }
        .unwrap();
        let mut writer = StreamingWriter::new(path.clone(), "xml").expect("XML writer");
        writer.write_chunk(&empty).expect("typed empty chunk");
        assert!(
            !path.as_path().exists(),
            "output stays staged until finalization"
        );
        writer.finalize().expect("publish typed empty XML");

        let output = std::fs::read_to_string(path.as_path()).unwrap();
        let restored = read_generated_xml_to_dataframe(&output).expect("empty XML consumer");
        assert_eq!(restored.shape(), (0, 3));
        let names = restored
            .columns()
            .iter()
            .map(|column| column.name().as_str())
            .collect::<Vec<_>>();
        assert_eq!(names, ["zeta", "metadata", "alpha"]);
    }

    #[test]
    fn xml_streaming_without_schema_fails_closed() {
        let dir = test_temp_dir();
        for (file_name, write_no_columns) in [("no-chunks.xml", false), ("no-columns.xml", true)] {
            let path = relative_output_path(&dir, file_name);
            let mut writer = StreamingWriter::new(path.clone(), "xml").expect("XML writer");
            if write_no_columns {
                assert!(matches!(
                    writer.write_chunk(&DataFrame::default()),
                    Err(ExecutorError::DataLoading(_))
                ));
            }
            assert!(matches!(
                writer.finalize(),
                Err(ExecutorError::DataLoading(_))
            ));
            assert!(
                !path.as_path().exists(),
                "schema-less XML must not be published"
            );
        }
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn staged_parquet_writer_finalize_without_chunks_fails_closed() {
        let dir = test_temp_dir();
        let path = relative_output_path(&dir, "empty.parquet");

        let writer =
            create_staged_parquet_writer(path.clone(), ConfigParquetCompression::Snappy).unwrap();
        let error = writer
            .finalize()
            .expect_err("empty parquet stream should fail closed");

        assert!(matches!(error, ExecutorError::DataLoading(_)));
        assert!(
            !path.as_path().exists(),
            "empty parquet finalization must not create an output file"
        );
    }
}
