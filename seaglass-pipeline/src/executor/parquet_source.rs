use super::{data_loading, source_bounded_chunk_size, ExecutionOptions, ExecutorError};
use polars::prelude::{DataFrame, ParquetReader};
use polars_io::parquet::read::FileMetadata;
use polars_io::SerReader;
use polars_parquet::parquet::metadata::RowGroupMetadata;
use seaglass_types::pipeline::Pipeline;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;

/// Retains the footer and file handle once, then decodes only the next row
/// group. Injecting a one-group metadata view preserves original file offsets
/// without `with_slice` rescanning all preceding groups on each read.
pub(super) struct SourceBoundedParquetSource {
    file: File,
    metadata: FileMetadata,
    groups: std::collections::VecDeque<RowGroupMetadata>,
    next_group_index: usize,
    emitted_empty: bool,
    max_rows: usize,
    max_bytes: u64,
}

impl SourceBoundedParquetSource {
    pub(super) fn new(
        pipeline: &Pipeline,
        options: &ExecutionOptions,
    ) -> Result<Self, ExecutorError> {
        let input = pipeline.io.input_files().first().ok_or_else(|| {
            ExecutorError::Configuration(
                "source-bounded Parquet requires one input file".to_string(),
            )
        })?;
        let default_policy;
        let policy = if let Some(policy) = options.input_load_policy.as_ref() {
            policy
        } else {
            default_policy =
                data_loading::FileLoadPolicy::for_input_files(pipeline.io.input_files());
            &default_policy
        };
        let path = data_loading::validate_input_path(input, policy)?;
        let file = File::open(path).map_err(|error| {
            ExecutorError::IoError(format!("Failed to open Parquet source: {error}"))
        })?;
        let config = options.effective_streaming_config();
        let max_rows = source_bounded_chunk_size(options)?
            .min(crate::streaming::writer::StreamingSinkLimits::default().max_chunk_rows);
        let max_bytes = config
            .max_chunk_memory_mb
            .checked_mul(1024 * 1024)
            .filter(|bytes| *bytes > 0)
            .ok_or_else(|| {
                ExecutorError::Configuration(
                    "Parquet row-group byte budget must be positive and fit in u64".to_string(),
                )
            })?;
        Self::from_file(file, max_rows, max_bytes)
    }

    fn from_file(mut file: File, max_rows: usize, max_bytes: u64) -> Result<Self, ExecutorError> {
        admit_footer(&mut file, max_bytes)?;
        let mut metadata = {
            let mut reader = ParquetReader::new(&mut file);
            let shared = reader
                .get_metadata()
                .map_err(|error| {
                    ExecutorError::DataLoading(format!("Failed to read Parquet footer: {error}"))
                })?
                .clone();
            drop(reader);
            Arc::try_unwrap(shared).unwrap_or_else(|shared| (*shared).clone())
        };
        let groups = std::mem::take(&mut metadata.row_groups).into();
        Ok(Self {
            file,
            metadata,
            groups,
            next_group_index: 0,
            emitted_empty: false,
            max_rows,
            max_bytes,
        })
    }

    pub(super) fn next_chunk(&mut self) -> Result<Option<DataFrame>, ExecutorError> {
        let group = self.groups.pop_front();
        if group.is_none() && (self.next_group_index != 0 || self.emitted_empty) {
            return Ok(None);
        }
        let mut one_group = self.metadata.clone();
        // Only the schema and shared footer buffer are cloned; row groups
        // have already moved to the forward-only queue.
        if let Some(group) = group {
            admit_group(&group, self.next_group_index, self.max_rows, self.max_bytes)?;
            one_group.num_rows = group.num_rows();
            one_group.max_row_group_height = group.num_rows();
            one_group.row_groups.push(group);
            self.next_group_index += 1;
        } else {
            one_group.num_rows = 0;
            one_group.max_row_group_height = 0;
            self.emitted_empty = true;
        }
        let mut reader = ParquetReader::new(&mut self.file);
        reader.set_metadata(Arc::new(one_group));
        reader.finish().map(Some).map_err(|error| {
            ExecutorError::DataLoading(format!("Failed to decode Parquet row group: {error}"))
        })
    }
}

/// Public preflight: refuse a Parquet path without reading row groups.
///
/// Checks the mandatory header/footer markers and the footer length the readers require;
/// `seaglass-cli validate` uses it so a text file named `.parquet` fails before a run.
/// The column names a Parquet file's footer declares, or `None` when the
/// footer cannot be read.
pub(crate) fn parquet_input_column_names(path: &std::path::Path) -> Option<Vec<String>> {
    let mut file = File::open(path).ok()?;
    let schema = ParquetReader::new(&mut file).schema().ok()?;
    Some(schema.iter_names().map(|name| name.to_string()).collect())
}

pub(crate) fn parquet_input_schema(path: &std::path::Path) -> Option<polars::prelude::Schema> {
    let mut file = File::open(path).ok()?;
    let schema = ParquetReader::new(&mut file).schema().ok()?;
    Some(
        schema
            .iter_values()
            .map(|field| polars::prelude::Field::from(field))
            .collect(),
    )
}

pub(crate) fn validate_parquet_input_file(path: &std::path::Path) -> Result<(), String> {
    let mut file =
        File::open(path).map_err(|error| format!("Failed to open Parquet file: {error}"))?;
    let size = file
        .metadata()
        .map_err(|error| format!("Failed to inspect Parquet file: {error}"))?
        .len();
    if size < 12 {
        return Err(
            "Parquet file must contain a header and footer with at least 12 bytes".to_string(),
        );
    }
    file.seek(SeekFrom::Start(0))
        .and_then(|_| {
            let mut header = [0_u8; 4];
            file.read_exact(&mut header)?;
            Ok(header)
        })
        .map_err(|error| format!("Failed to read Parquet header: {error}"))
        .and_then(|header| {
            if &header == b"PAR1" {
                Ok(())
            } else {
                Err("Parquet file has an invalid header marker".to_string())
            }
        })?;
    admit_footer(&mut file, u64::MAX).map_err(|error| error.to_string())
}

fn admit_footer(file: &mut File, max_bytes: u64) -> Result<(), ExecutorError> {
    let size = file.metadata().map_err(ExecutorError::from)?.len();
    if size < 8 {
        return Err(ExecutorError::DataLoading(
            "Parquet file has no footer".to_string(),
        ));
    }
    file.seek(SeekFrom::End(-8)).map_err(ExecutorError::from)?;
    let mut trailer = [0_u8; 8];
    file.read_exact(&mut trailer).map_err(ExecutorError::from)?;
    if &trailer[4..] != b"PAR1" {
        return Err(ExecutorError::DataLoading(
            "Parquet file has an invalid footer marker".to_string(),
        ));
    }
    let footer_bytes = u64::from(u32::from_le_bytes([
        trailer[0], trailer[1], trailer[2], trailer[3],
    ]));
    if footer_bytes > size - 8 {
        return Err(ExecutorError::DataLoading(
            "Parquet footer exceeds the source file".to_string(),
        ));
    }
    if footer_bytes > max_bytes {
        return Err(ExecutorError::MemoryBudgetExceeded {
            requested_bytes: footer_bytes,
            limit_bytes: max_bytes,
        });
    }
    Ok(())
}

fn admit_group(
    group: &RowGroupMetadata,
    index: usize,
    max_rows: usize,
    max_bytes: u64,
) -> Result<(), ExecutorError> {
    if group.num_rows() > max_rows {
        return Err(ExecutorError::Configuration(format!(
            "Parquet row group {index} has {} rows, exceeding the streaming chunk size {max_rows}; raise the streaming chunk size (--streaming-chunk-size) or re-write the file with smaller row groups",
            group.num_rows()
        )));
    }
    // Check both the group-level claim and individual column totals: a
    // malformed footer cannot understate one column's allocation or the sum.
    let mut uncompressed = u64::try_from(group.total_byte_size()).unwrap_or(u64::MAX);
    let mut column_uncompressed = 0_u64;
    let mut encoded = 0_u64;
    for column in group.parquet_columns() {
        let raw = u64::try_from(column.uncompressed_size()).map_err(|_| {
            ExecutorError::DataLoading(format!(
                "Parquet row group {index} has negative uncompressed column size"
            ))
        })?;
        let compressed = u64::try_from(column.compressed_size()).map_err(|_| {
            ExecutorError::DataLoading(format!(
                "Parquet row group {index} has negative encoded column size"
            ))
        })?;
        column_uncompressed = column_uncompressed.saturating_add(raw);
        encoded = encoded.saturating_add(compressed);
    }
    uncompressed = uncompressed.max(column_uncompressed);
    for size in [uncompressed, encoded] {
        if size > max_bytes {
            return Err(ExecutorError::MemoryBudgetExceeded {
                requested_bytes: size,
                limit_bytes: max_bytes,
            });
        }
    }
    Ok(())
}
