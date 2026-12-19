//! Per-column value digests for the canonical DataFrame digest.
//!
//! Every scalar column is reduced to one 32-byte BLAKE3 digest (specified on
//! [`super::dataframe_content_digest`]) built from digests of fixed row
//! segments. Segment digests are independent of chunk layout and of each other,
//! so large frames compute them on scoped worker threads; results are combined
//! in column and row order, which keeps the digest independent of scheduling.

use super::{DataFrameDigestError, column_encoding_error};
use polars::prelude::{
    AnyValue, Column, DataType, Float32Type, Float64Type, Int8Type, Int16Type, Int32Type,
    Int64Type, Int128Type, PolarsNumericType, Series, UInt8Type, UInt16Type, UInt32Type,
    UInt64Type,
};
use std::num::NonZeroUsize;

/// Versioned tag that starts every column digest.
const COLUMN_MATERIAL_TAG: &[u8] = b"seaglass.dataframe.column.v1";
/// Versioned tag that starts every row-segment material stream.
const SEGMENT_MATERIAL_TAG: &[u8] = b"seaglass.dataframe.column-segment.v1";
/// Rows per column segment; the last segment of a column may be shorter.
pub(super) const SEGMENT_ROWS: usize = 64 * 1024;
/// Staged material bytes that trigger one BLAKE3 update.
const MATERIAL_FLUSH_BYTES: usize = 64 * 1024;
/// Frames with at least this many cells hash scalar columns on worker threads.
///
/// Measured on 10-column frames: parallel segment hashing beats sequential from
/// about 50k cells for string-heavy frames and about 250k cells for numeric
/// frames; below that, thread start-up costs more than it saves. 400k sits
/// above both crossovers, so small frames stay sequential.
pub(super) const PARALLEL_DIGEST_MIN_CELLS: usize = 400_000;
/// Validity byte for a present row.
const VALID_ROW: u8 = 1;
/// Validity byte for a null row.
const NULL_ROW: u8 = 0;
/// Single canonical quiet-NaN bit pattern for `f16` values.
const CANONICAL_F16_NAN_BITS: u16 = 0x7e00;
/// Single canonical quiet-NaN bit pattern for `f32` values.
const CANONICAL_F32_NAN_BITS: u32 = 0x7fc0_0000;
/// Single canonical quiet-NaN bit pattern for `f64` values.
const CANONICAL_F64_NAN_BITS: u64 = 0x7ff8_0000_0000_0000;

/// BLAKE3 digest of one column's canonical value material.
pub(super) type ColumnDigest = [u8; blake3::OUT_LEN];
pub(super) type ColumnDigestResult = Result<ColumnDigest, DataFrameDigestError>;

/// Worker threads to use for a frame of `width` x `height` cells.
pub(super) fn column_digest_workers(width: usize, height: usize) -> usize {
    if width.saturating_mul(height) < PARALLEL_DIGEST_MIN_CELLS {
        return 1;
    }
    std::thread::available_parallelism().map_or(1, NonZeroUsize::get)
}

/// One row segment of one selected column.
#[derive(Clone, Copy)]
struct SegmentTask {
    column: usize,
    offset: usize,
    len: usize,
}

/// Digest the columns at `selected` indexes with up to `workers` threads.
///
/// The returned vector has one slot per column; unselected slots are `None`.
pub(super) fn scalar_column_digests(
    columns: &[Column],
    selected: &[usize],
    workers: usize,
) -> Vec<Option<ColumnDigestResult>> {
    debug_assert!(workers >= 1);
    debug_assert!(selected.iter().all(|index| *index < columns.len()));
    let tasks = segment_tasks(columns, selected);
    let thread_count = workers.min(tasks.len());
    let segment_digests = if thread_count > 1 {
        parallel_segment_digests(columns, &tasks, thread_count)
    } else {
        tasks
            .iter()
            .map(|task| segment_digest(columns, *task))
            .collect()
    };
    combine_segment_digests(columns.len(), selected, &tasks, segment_digests)
}

/// Segment tasks grouped by column in `selected` order, rows ascending.
fn segment_tasks(columns: &[Column], selected: &[usize]) -> Vec<SegmentTask> {
    let mut tasks = Vec::new();
    for column in selected {
        let len = columns[*column].len();
        for offset in (0..len).step_by(SEGMENT_ROWS) {
            tasks.push(SegmentTask {
                column: *column,
                offset,
                len: SEGMENT_ROWS.min(len - offset),
            });
        }
    }
    tasks
}

/// Column digest = BLAKE3(column tag ++ segment digests in row order).
fn combine_segment_digests(
    column_count: usize,
    selected: &[usize],
    tasks: &[SegmentTask],
    segment_digests: Vec<ColumnDigestResult>,
) -> Vec<Option<ColumnDigestResult>> {
    debug_assert_eq!(tasks.len(), segment_digests.len());
    let mut hashers: Vec<Option<Result<blake3::Hasher, DataFrameDigestError>>> =
        (0..column_count).map(|_| None).collect();
    for column in selected {
        let mut hasher = blake3::Hasher::new();
        hasher.update(COLUMN_MATERIAL_TAG);
        hashers[*column] = Some(Ok(hasher));
    }
    for (task, segment) in tasks.iter().zip(segment_digests) {
        let slot = &mut hashers[task.column];
        match (slot.as_mut(), segment) {
            (Some(Ok(hasher)), Ok(digest)) => {
                hasher.update(&digest);
            }
            (Some(Ok(_)), Err(error)) => *slot = Some(Err(error)),
            _ => {}
        }
    }
    hashers
        .into_iter()
        .map(|slot| slot.map(|hasher| hasher.map(|hasher| *hasher.finalize().as_bytes())))
        .collect()
}

/// Work-sharing segment digests on scoped threads; panics propagate to the caller.
#[cfg(not(target_arch = "wasm32"))]
fn parallel_segment_digests(
    columns: &[Column],
    tasks: &[SegmentTask],
    thread_count: usize,
) -> Vec<ColumnDigestResult> {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let next_task = AtomicUsize::new(0);
    let next_task = &next_task;
    let mut done: Vec<(usize, ColumnDigestResult)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..thread_count)
            .map(|_| {
                scope.spawn(move || {
                    let mut done = Vec::new();
                    loop {
                        let index = next_task.fetch_add(1, Ordering::Relaxed);
                        let Some(task) = tasks.get(index) else {
                            return done;
                        };
                        done.push((index, segment_digest(columns, *task)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| match worker.join() {
                Ok(done) => done,
                Err(panic) => std::panic::resume_unwind(panic),
            })
            .collect()
    });
    done.sort_unstable_by_key(|(index, _)| *index);
    debug_assert_eq!(done.len(), tasks.len());
    done.into_iter().map(|(_, digest)| digest).collect()
}

/// wasm32 has no threads: compute the same digests sequentially.
#[cfg(target_arch = "wasm32")]
fn parallel_segment_digests(
    columns: &[Column],
    tasks: &[SegmentTask],
    _thread_count: usize,
) -> Vec<ColumnDigestResult> {
    tasks
        .iter()
        .map(|task| segment_digest(columns, *task))
        .collect()
}

fn segment_digest(columns: &[Column], task: SegmentTask) -> ColumnDigestResult {
    let column = &columns[task.column];
    let column_name = column.name().as_str();
    let offset = i64::try_from(task.offset)
        .map_err(|error| column_encoding_error(column_name, error.to_string()))?;
    let segment = column.as_materialized_series().slice(offset, task.len);
    let physical = segment.to_physical_repr();
    debug_assert_eq!(physical.len(), task.len);
    let mut material = SegmentMaterial::new();
    write_validity(&mut material, &physical);
    write_values(&mut material, &physical, column_name)?;
    Ok(material.finish())
}

/// `u64-le(null_count)`, then one validity byte per row when any row is null.
fn write_validity(material: &mut SegmentMaterial, series: &Series) {
    let null_count = series.null_count();
    material.push_bytes(&len_le(null_count));
    if null_count == 0 {
        return;
    }
    for valid in series.is_not_null().no_null_iter() {
        material.push_byte(if valid { VALID_ROW } else { NULL_ROW });
    }
}

/// Values for every row in order; null slots are written as zero values.
fn write_values(
    material: &mut SegmentMaterial,
    series: &Series,
    column_name: &str,
) -> Result<(), DataFrameDigestError> {
    match series.dtype() {
        DataType::Null => {}
        DataType::Boolean => {
            let values = series
                .bool()
                .map_err(|error| column_encoding_error(column_name, error.to_string()))?;
            for array in values.downcast_iter() {
                for value in array.iter() {
                    material.push_byte(u8::from(value == Some(true)));
                }
            }
        }
        DataType::String => {
            let values = series
                .str()
                .map_err(|error| column_encoding_error(column_name, error.to_string()))?;
            for array in values.downcast_iter() {
                for value in array.iter() {
                    material.push_len_prefixed(value.map_or(&[], str::as_bytes));
                }
            }
        }
        DataType::Binary => {
            let values = series
                .binary()
                .map_err(|error| column_encoding_error(column_name, error.to_string()))?;
            for array in values.downcast_iter() {
                for value in array.iter() {
                    material.push_len_prefixed(value.unwrap_or_default());
                }
            }
        }
        DataType::UInt128 | DataType::Float16 => {
            write_feature_gated_values(material, series, column_name)?;
        }
        _ => write_numeric_values(material, series, column_name)?,
    }
    Ok(())
}

fn write_numeric_values(
    material: &mut SegmentMaterial,
    series: &Series,
    column_name: &str,
) -> Result<(), DataFrameDigestError> {
    match series.dtype() {
        DataType::Int8 => write_primitive_values::<Int8Type>(material, series, column_name),
        DataType::Int16 => write_primitive_values::<Int16Type>(material, series, column_name),
        DataType::Int32 => write_primitive_values::<Int32Type>(material, series, column_name),
        DataType::Int64 => write_primitive_values::<Int64Type>(material, series, column_name),
        DataType::Int128 => write_primitive_values::<Int128Type>(material, series, column_name),
        DataType::UInt8 => write_primitive_values::<UInt8Type>(material, series, column_name),
        DataType::UInt16 => write_primitive_values::<UInt16Type>(material, series, column_name),
        DataType::UInt32 => write_primitive_values::<UInt32Type>(material, series, column_name),
        DataType::UInt64 => write_primitive_values::<UInt64Type>(material, series, column_name),
        DataType::Float32 => write_primitive_values::<Float32Type>(material, series, column_name),
        DataType::Float64 => write_primitive_values::<Float64Type>(material, series, column_name),
        other => Err(column_encoding_error(
            column_name,
            format!("no typed digest encoding for physical dtype '{other}'"),
        )),
    }
}

/// Hash each chunk's value buffer, zeroing null slots so their contents never matter.
fn write_primitive_values<T>(
    material: &mut SegmentMaterial,
    series: &Series,
    column_name: &str,
) -> Result<(), DataFrameDigestError>
where
    T: PolarsNumericType,
    T::Native: DigestNative,
{
    let values = series
        .unpack::<T>()
        .map_err(|error| column_encoding_error(column_name, error.to_string()))?;
    for array in values.downcast_iter() {
        let chunk: &[T::Native] = array.values();
        match array
            .validity()
            .filter(|validity| validity.unset_bits() > 0)
        {
            None => material.push_native_values(chunk),
            Some(validity) => {
                for (value, valid) in chunk.iter().zip(validity.iter()) {
                    if valid {
                        material.push_native(*value);
                    } else {
                        material.push_zeroes(size_of::<T::Native>());
                    }
                }
            }
        }
    }
    Ok(())
}

/// Row-wise fallback for dtypes whose typed arrays need Polars features this
/// workspace does not enable (`dtype-u128`, `dtype-f16`).
fn write_feature_gated_values(
    material: &mut SegmentMaterial,
    series: &Series,
    column_name: &str,
) -> Result<(), DataFrameDigestError> {
    let null_width = if matches!(series.dtype(), DataType::UInt128) {
        size_of::<u128>()
    } else {
        size_of::<u16>()
    };
    for row_index in 0..series.len() {
        let value = series
            .get(row_index)
            .map_err(|error| column_encoding_error(column_name, error.to_string()))?;
        match value {
            AnyValue::Null => material.push_zeroes(null_width),
            AnyValue::UInt128(value) => material.push_native(value),
            AnyValue::Float16(value) => material.push_native(if value.is_nan() {
                CANONICAL_F16_NAN_BITS
            } else {
                value.to_bits()
            }),
            other => {
                return Err(column_encoding_error(
                    column_name,
                    format!("value dtype mismatch: '{}'", other.dtype()),
                ));
            }
        }
    }
    Ok(())
}

/// Primitive numbers with a fixed little-endian digest encoding.
///
/// Implemented only for primitive integer and IEEE float types; `NoUninit`
/// lets null-free canonical chunks be hashed as bytes without copying.
trait DigestNative: bytemuck::NoUninit {
    /// Append the canonical little-endian bytes of `self`.
    fn append_le(self, buffer: &mut Vec<u8>);

    /// Whether some value's in-memory bytes differ from its canonical bytes.
    fn needs_canonicalization(values: &[Self]) -> bool;
}

macro_rules! impl_integer_digest_native {
    ($($native:ty),* $(,)?) => {
        $(
            impl DigestNative for $native {
                fn append_le(self, buffer: &mut Vec<u8>) {
                    buffer.extend_from_slice(&self.to_le_bytes());
                }

                fn needs_canonicalization(_values: &[Self]) -> bool {
                    false
                }
            }
        )*
    };
}

impl_integer_digest_native!(i8, i16, i32, i64, i128, u8, u16, u32, u64, u128);

impl DigestNative for f32 {
    fn append_le(self, buffer: &mut Vec<u8>) {
        let bits = if self.is_nan() {
            CANONICAL_F32_NAN_BITS
        } else {
            self.to_bits()
        };
        buffer.extend_from_slice(&bits.to_le_bytes());
    }

    fn needs_canonicalization(values: &[Self]) -> bool {
        values.iter().any(|value| value.is_nan())
    }
}

impl DigestNative for f64 {
    fn append_le(self, buffer: &mut Vec<u8>) {
        let bits = if self.is_nan() {
            CANONICAL_F64_NAN_BITS
        } else {
            self.to_bits()
        };
        buffer.extend_from_slice(&bits.to_le_bytes());
    }

    fn needs_canonicalization(values: &[Self]) -> bool {
        values.iter().any(|value| value.is_nan())
    }
}

/// Buffered BLAKE3 input for one row segment's value material.
struct SegmentMaterial {
    hasher: blake3::Hasher,
    pending: Vec<u8>,
}

impl SegmentMaterial {
    fn new() -> Self {
        let mut hasher = blake3::Hasher::new();
        hasher.update(SEGMENT_MATERIAL_TAG);
        Self {
            hasher,
            pending: Vec::with_capacity(MATERIAL_FLUSH_BYTES),
        }
    }

    fn push_byte(&mut self, byte: u8) {
        self.pending.push(byte);
        self.flush_if_full();
    }

    fn push_bytes(&mut self, bytes: &[u8]) {
        self.pending.extend_from_slice(bytes);
        self.flush_if_full();
    }

    fn push_zeroes(&mut self, count: usize) {
        self.pending
            .resize(self.pending.len().saturating_add(count), 0);
        self.flush_if_full();
    }

    /// `u64-le(len) ++ bytes`; payloads at or above the batch size bypass the buffer.
    fn push_len_prefixed(&mut self, bytes: &[u8]) {
        self.pending.extend_from_slice(&len_le(bytes.len()));
        if bytes.len() >= MATERIAL_FLUSH_BYTES {
            self.flush();
            self.hasher.update(bytes);
            return;
        }
        self.push_bytes(bytes);
    }

    fn push_native<N: DigestNative>(&mut self, value: N) {
        value.append_le(&mut self.pending);
        self.flush_if_full();
    }

    /// Hash a null-free chunk; canonical chunks are fed to BLAKE3 in one update.
    fn push_native_values<N: DigestNative>(&mut self, values: &[N]) {
        if N::needs_canonicalization(values) {
            for value in values {
                self.push_native(*value);
            }
            return;
        }
        self.update_canonical_native(values);
    }

    #[cfg(target_endian = "little")]
    fn update_canonical_native<N: DigestNative>(&mut self, values: &[N]) {
        self.flush();
        self.hasher.update(native_le_bytes(values));
    }

    #[cfg(not(target_endian = "little"))]
    fn update_canonical_native<N: DigestNative>(&mut self, values: &[N]) {
        for value in values {
            self.push_native(*value);
        }
    }

    fn flush_if_full(&mut self) {
        if self.pending.len() >= MATERIAL_FLUSH_BYTES {
            self.flush();
        }
    }

    fn flush(&mut self) {
        if !self.pending.is_empty() {
            self.hasher.update(&self.pending);
            self.pending.clear();
        }
    }

    fn finish(mut self) -> ColumnDigest {
        self.flush();
        *self.hasher.finalize().as_bytes()
    }
}

/// View canonical primitive values as their in-memory (little-endian) bytes.
#[cfg(target_endian = "little")]
fn native_le_bytes<N: DigestNative>(values: &[N]) -> &[u8] {
    // On little-endian targets each value's memory equals its `to_le_bytes`;
    // callers only pass slices without non-canonical NaNs.
    bytemuck::must_cast_slice(values)
}

fn len_le(len: usize) -> [u8; size_of::<u64>()] {
    u64::try_from(len).unwrap_or(u64::MAX).to_le_bytes()
}
