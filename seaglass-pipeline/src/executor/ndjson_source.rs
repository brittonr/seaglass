use super::{data_loading, source_bounded_chunk_size, ExecutionOptions, ExecutorError};
use polars::prelude::{DataFrame, DataType, JsonFormat, JsonReader, SchemaRef, SerReader};
use seaglass_types::pipeline::Pipeline;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Cursor};

const SCHEMA_SAMPLE_ROWS: usize = 100;
const MAX_NDJSON_RECORD_BYTES: usize = 8 * 1024 * 1024;
const MAX_NDJSON_SCHEMA_SAMPLE_BYTES: usize = 16 * 1024 * 1024;
const MAX_NDJSON_CHUNK_BYTES: usize = 64 * 1024 * 1024;

/// Reads one complete JSON object per physical line. Only the schema sample and
/// current chunk are retained; a record with no newline is still a final row.
pub(super) struct SourceBoundedNdjsonSource<R: BufRead> {
    reader: R,
    pending: VecDeque<(usize, Vec<u8>)>,
    schema: SchemaRef,
    chunk_size: usize,
    line_number: usize,
    finished: bool,
}

impl SourceBoundedNdjsonSource<BufReader<std::fs::File>> {
    pub(super) fn new(
        pipeline: &Pipeline,
        options: &ExecutionOptions,
    ) -> Result<Self, ExecutorError> {
        let input_path = pipeline.io.input_files().first().ok_or_else(|| {
            ExecutorError::Configuration(
                "source-bounded NDJSON requires one input file".to_string(),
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
        let path = data_loading::validate_input_path(input_path, policy)?;
        let file = std::fs::File::open(path).map_err(|error| {
            ExecutorError::IoError(format!("Failed to open NDJSON source: {error}"))
        })?;
        Self::from_reader(BufReader::new(file), source_bounded_chunk_size(options)?)
    }
}

impl<R: BufRead> SourceBoundedNdjsonSource<R> {
    pub(super) fn from_reader(reader: R, chunk_size: usize) -> Result<Self, ExecutorError> {
        if chunk_size == 0 {
            return Err(ExecutorError::Configuration(
                "NDJSON chunk size must be positive".to_string(),
            ));
        }
        let mut source = Self {
            reader,
            pending: VecDeque::with_capacity(SCHEMA_SAMPLE_ROWS),
            schema: Default::default(),
            chunk_size,
            line_number: 0,
            finished: false,
        };
        let mut sample = Vec::new();
        for _ in 0..SCHEMA_SAMPLE_ROWS {
            let Some((line_number, line)) = source.next_line()? else {
                break;
            };
            parse_object(&line, line_number)?;
            let encoded_len = line.len() + usize::from(!line.ends_with(b"\n"));
            if encoded_len > MAX_NDJSON_SCHEMA_SAMPLE_BYTES.saturating_sub(sample.len()) {
                return Err(ExecutorError::DataLoading(format!(
                    "NDJSON schema sample exceeds the {}-byte budget at line {line_number}",
                    MAX_NDJSON_SCHEMA_SAMPLE_BYTES
                )));
            }
            sample.extend_from_slice(&line);
            if !line.ends_with(b"\n") {
                sample.push(b'\n');
            }
            source.pending.push_back((line_number, line));
        }
        if source.pending.is_empty() {
            return Err(ExecutorError::DataLoading(
                "NDJSON source has no records".to_string(),
            ));
        }
        let inferred = JsonReader::new(Cursor::new(sample))
            .with_json_format(JsonFormat::JsonLines)
            .finish()
            .map_err(|error| {
                ExecutorError::DataLoading(format!("Failed to infer NDJSON schema: {error}"))
            })?;
        source.schema = inferred.schema().clone();
        Ok(source)
    }

    fn next_line(&mut self) -> Result<Option<(usize, Vec<u8>)>, ExecutorError> {
        if self.finished {
            return Ok(None);
        }
        let mut line = Vec::new();
        loop {
            let available = self.reader.fill_buf().map_err(|error| {
                ExecutorError::IoError(format!("Failed to read NDJSON line: {error}"))
            })?;
            if available.is_empty() {
                self.finished = true;
                if line.is_empty() {
                    return Ok(None);
                }
                break;
            }
            let end = available
                .iter()
                .position(|byte| *byte == b'\n')
                .map(|index| index + 1);
            let consumed = end.unwrap_or(available.len());
            if consumed > MAX_NDJSON_RECORD_BYTES.saturating_sub(line.len()) {
                return Err(ExecutorError::DataLoading(format!(
                    "NDJSON line {} exceeds the {}-byte record limit",
                    self.line_number + 1,
                    MAX_NDJSON_RECORD_BYTES
                )));
            }
            line.extend_from_slice(&available[..consumed]);
            self.reader.consume(consumed);
            if end.is_some() {
                break;
            }
        }
        self.line_number += 1;
        if line.iter().all(u8::is_ascii_whitespace) {
            return Err(ExecutorError::DataLoading(format!(
                "NDJSON line {} is empty; expected one JSON object",
                self.line_number
            )));
        }
        Ok(Some((self.line_number, line)))
    }

    pub(super) fn next_chunk(&mut self) -> Result<Option<DataFrame>, ExecutorError> {
        let mut bytes = Vec::new();
        let mut row_count = 0;
        while row_count < self.chunk_size {
            let next = match self.pending.pop_front() {
                Some(line) => Some(line),
                None => self.next_line()?,
            };
            let Some((line_number, line)) = next else {
                break;
            };
            let row = parse_object(&line, line_number)?;
            for (field, value) in &row {
                let Some(dtype) = self.schema.get(field.as_str()) else {
                    return Err(ExecutorError::DataLoading(format!(
                        "NDJSON line {line_number} contains field '{field}' outside the inferred schema"
                    )));
                };
                if !matches_json_dtype(value, dtype) {
                    return Err(ExecutorError::DataLoading(format!(
                        "NDJSON line {line_number} field '{field}' conflicts with inferred type {dtype}"
                    )));
                }
            }
            let encoded_len = line.len() + usize::from(!line.ends_with(b"\n"));
            if encoded_len > MAX_NDJSON_CHUNK_BYTES.saturating_sub(bytes.len()) {
                if row_count == 0 {
                    return Err(ExecutorError::DataLoading(format!(
                        "NDJSON line {line_number} exceeds the {}-byte chunk budget",
                        MAX_NDJSON_CHUNK_BYTES
                    )));
                }
                self.pending.push_front((line_number, line));
                break;
            }
            bytes.extend_from_slice(&line);
            if !line.ends_with(b"\n") {
                bytes.push(b'\n');
            }
            row_count += 1;
        }
        if row_count == 0 {
            return Ok(None);
        }
        JsonReader::new(Cursor::new(bytes))
            .with_json_format(JsonFormat::JsonLines)
            .with_schema(self.schema.clone())
            .finish()
            .map(Some)
            .map_err(|error| {
                ExecutorError::DataLoading(format!("Failed to decode NDJSON chunk: {error}"))
            })
    }
}

fn parse_object(
    line: &[u8],
    line_number: usize,
) -> Result<serde_json::Map<String, serde_json::Value>, ExecutorError> {
    serde_json::from_slice(line).map_err(|error| {
        ExecutorError::DataLoading(format!(
            "Invalid NDJSON object at line {line_number}: {error}"
        ))
    })
}

fn matches_json_dtype(value: &serde_json::Value, dtype: &DataType) -> bool {
    if value.is_null() {
        return true;
    }
    match dtype {
        DataType::Boolean => value.is_boolean(),
        DataType::Int8
        | DataType::Int16
        | DataType::Int32
        | DataType::Int64
        | DataType::UInt8
        | DataType::UInt16
        | DataType::UInt32
        | DataType::UInt64 => value.is_i64() || value.is_u64(),
        DataType::Float32 | DataType::Float64 => value.is_number(),
        DataType::String => value.is_string(),
        DataType::List(inner) => value
            .as_array()
            .is_some_and(|items| items.iter().all(|item| matches_json_dtype(item, inner))),
        DataType::Struct(fields) => value.as_object().is_some_and(|object| {
            object.iter().all(|(name, value)| {
                fields.iter().any(|field| {
                    field.name().as_str() == name.as_str()
                        && matches_json_dtype(value, field.dtype())
                })
            })
        }),
        DataType::Null => false,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ndjson_chunks_reject_late_schema_changes_without_reading_full_source() {
        let mut input = (1..=100).fold(String::new(), |mut input, id| {
            std::fmt::Write::write_fmt(&mut input, format_args!("{{\"id\":{id}}}\n"))
                .expect("writing to a String cannot fail");
            input
        });
        input.push_str("{\"id\":\"bad\"}\n");
        let mut source =
            SourceBoundedNdjsonSource::from_reader(Cursor::new(input.into_bytes()), 50)
                .expect("NDJSON schema should be inferred");
        assert_eq!(
            source
                .next_chunk()
                .expect("first chunk")
                .expect("first rows")
                .height(),
            50
        );
        assert_eq!(
            source
                .next_chunk()
                .expect("second chunk")
                .expect("second rows")
                .height(),
            50
        );
        let error = source
            .next_chunk()
            .expect_err("late type drift must reject");
        assert!(error.to_string().contains("line 101"));
    }

    #[test]
    fn ndjson_rejects_blank_physical_record_with_line_number() {
        let input = Cursor::new(b"{\"id\":1}\n  \r\n{\"id\":2}\n");
        let error = match SourceBoundedNdjsonSource::from_reader(input, 1) {
            Ok(_) => panic!("blank physical record must reject NDJSON ingestion"),
            Err(error) => error,
        };
        assert!(error.to_string().contains("line 2"));
        assert!(error.to_string().contains("empty"));
    }
}
