//! Chunk-boundary-invariant rolling BLAKE3-256 integrity hasher for DataFrame streams.
//!
//! Hashing row-by-row after locking the column schema ensures that feeding
//! 10 chunks of 5,000 rows produces the exact same BLAKE3-256 digest as
//! hashing one single-shot 50,000-row DataFrame.

type ExecError = crate::executor::ExecutorError;

const ROLLING_FRAME_DOMAIN: &[u8] = b"seaglass.ooc.rolling-frame.v1\0";
const ROLLING_FRAME_TRAILER: &[u8] = b"\xFFseaglass.ooc.total-rows:";

/// Incremental BLAKE3-256 hasher over streamed DataFrame batches.
pub struct RollingFrameHasher {
    hasher: blake3::Hasher,
    schema_signature: Option<Vec<(String, String)>>,
    total_rows_count: u64,
}

impl RollingFrameHasher {
    /// Create a fresh rolling frame integrity hasher.
    pub fn new() -> Self {
        let mut hasher = blake3::Hasher::new();
        hasher.update(ROLLING_FRAME_DOMAIN);
        Self {
            hasher,
            schema_signature: None,
            total_rows_count: 0,
        }
    }

    /// Return the total number of rows absorbed so far.
    pub const fn total_rows(&self) -> u64 {
        self.total_rows_count
    }

    /// Absorb one DataFrame chunk in row order after verifying schema parity.
    pub fn update_dataframe(
        &mut self,
        frame: &polars::prelude::DataFrame,
    ) -> Result<(), ExecError> {
        let columns = frame.columns();
        let current_schema = build_schema_signature(columns);
        self.lock_or_verify_schema(current_schema)?;

        let row_count = frame.height();
        let row_count_u64 = super::types::usize_to_u64(row_count, "chunk row count")?;
        for row_index in 0..row_count {
            for column in columns {
                let value = column.get(row_index).map_err(|error| {
                    ExecError::DataLoading(format!(
                        "failed to read cell for rolling digest at row {row_index}: {error}"
                    ))
                })?;
                self.absorb_any_value(&value);
            }
        }

        self.total_rows_count = self
            .total_rows_count
            .checked_add(row_count_u64)
            .ok_or_else(|| {
                ExecError::Configuration("rolling digest row counter overflowed u64".into())
            })?;
        debug_assert!(self.schema_signature.is_some());
        Ok(())
    }

    /// Finalize the stream and return the canonical lowercase BLAKE3-256 hex digest.
    pub fn finalize_hex(mut self) -> String {
        self.hasher.update(ROLLING_FRAME_TRAILER);
        self.hasher.update(&self.total_rows_count.to_le_bytes());
        let hex = self.hasher.finalize().to_hex().to_string();
        debug_assert_eq!(hex.len(), 64);
        hex
    }

    fn lock_or_verify_schema(&mut self, current: Vec<(String, String)>) -> Result<(), ExecError> {
        if let Some(expected) = self.schema_signature.as_ref() {
            if expected != &current {
                return Err(ExecError::ValidationFailed(
                    "out-of-core chunk schema diverged from earlier batches".to_string(),
                ));
            }
            return Ok(());
        }

        let col_count = super::types::usize_to_u64(current.len(), "column count")?;
        self.hasher.update(&col_count.to_le_bytes());
        for (name, dtype_label) in &current {
            self.absorb_length_prefixed_bytes(name.as_bytes());
            self.absorb_length_prefixed_bytes(dtype_label.as_bytes());
        }
        self.schema_signature = Some(current);
        Ok(())
    }

    pub(super) fn absorb_length_prefixed_bytes(&mut self, bytes: &[u8]) {
        let len_u64 = match u64::try_from(bytes.len()) {
            Ok(converted) => converted,
            Err(_) => u64::MAX,
        };
        self.hasher.update(&len_u64.to_le_bytes());
        self.hasher.update(bytes);
    }

    pub(super) fn absorb_any_value(&mut self, value: &polars::prelude::AnyValue<'_>) {
        if self.absorb_numeric_or_bool(value) {
            return;
        }
        match value {
            polars::prelude::AnyValue::Null => {
                self.hasher.update(&[0x00_u8]);
            }
            polars::prelude::AnyValue::String(text) => {
                self.hasher.update(&[0x0C_u8]);
                self.absorb_length_prefixed_bytes(text.as_bytes());
            }
            polars::prelude::AnyValue::StringOwned(text) => {
                self.hasher.update(&[0x0C_u8]);
                self.absorb_length_prefixed_bytes(text.as_str().as_bytes());
            }
            polars::prelude::AnyValue::Binary(bytes) => {
                self.hasher.update(&[0x0D_u8]);
                self.absorb_length_prefixed_bytes(bytes);
            }
            polars::prelude::AnyValue::BinaryOwned(bytes) => {
                self.hasher.update(&[0x0D_u8]);
                self.absorb_length_prefixed_bytes(bytes.as_slice());
            }
            polars::prelude::AnyValue::Date(days) => {
                self.hasher.update(&[0x0E_u8]);
                self.hasher.update(&days.to_le_bytes());
            }
            other => {
                self.hasher.update(&[0xFE_u8]);
                let rendered = other.to_string();
                self.absorb_length_prefixed_bytes(rendered.as_bytes());
            }
        }
    }

    pub(super) fn absorb_numeric_or_bool(&mut self, value: &polars::prelude::AnyValue<'_>) -> bool {
        match value {
            polars::prelude::AnyValue::Boolean(flag) => {
                self.hasher.update(&[0x01_u8, u8::from(*flag)]);
            }
            polars::prelude::AnyValue::Int8(num) => {
                self.hasher.update(&[0x02_u8]);
                self.hasher.update(&num.to_le_bytes());
            }
            polars::prelude::AnyValue::Int16(num) => {
                self.hasher.update(&[0x03_u8]);
                self.hasher.update(&num.to_le_bytes());
            }
            polars::prelude::AnyValue::Int32(num) => {
                self.hasher.update(&[0x04_u8]);
                self.hasher.update(&num.to_le_bytes());
            }
            polars::prelude::AnyValue::Int64(num) => {
                self.hasher.update(&[0x05_u8]);
                self.hasher.update(&num.to_le_bytes());
            }
            polars::prelude::AnyValue::UInt8(num) => {
                self.hasher.update(&[0x06_u8]);
                self.hasher.update(&num.to_le_bytes());
            }
            polars::prelude::AnyValue::UInt16(num) => {
                self.hasher.update(&[0x07_u8]);
                self.hasher.update(&num.to_le_bytes());
            }
            polars::prelude::AnyValue::UInt32(num) => {
                self.hasher.update(&[0x08_u8]);
                self.hasher.update(&num.to_le_bytes());
            }
            polars::prelude::AnyValue::UInt64(num) => {
                self.hasher.update(&[0x09_u8]);
                self.hasher.update(&num.to_le_bytes());
            }
            polars::prelude::AnyValue::Float32(num) => {
                self.hasher.update(&[0x0A_u8]);
                self.hasher.update(&canonical_f32_bits(*num).to_le_bytes());
            }
            polars::prelude::AnyValue::Float64(num) => {
                self.hasher.update(&[0x0B_u8]);
                self.hasher.update(&canonical_f64_bits(*num).to_le_bytes());
            }
            _ => return false,
        }
        true
    }
}

impl Default for RollingFrameHasher {
    fn default() -> Self {
        Self::new()
    }
}

/// Compute the canonical rolling BLAKE3-256 hex digest for a single materialized DataFrame.
pub fn rolling_dataframe_blake3(frame: &polars::prelude::DataFrame) -> Result<String, ExecError> {
    let mut hasher = RollingFrameHasher::new();
    hasher.update_dataframe(frame)?;
    let expected_rows = super::types::usize_to_u64(frame.height(), "frame row count")?;
    debug_assert_eq!(hasher.total_rows(), expected_rows);
    Ok(hasher.finalize_hex())
}

fn build_schema_signature(columns: &[polars::prelude::Column]) -> Vec<(String, String)> {
    let mut signature = Vec::with_capacity(columns.len());
    for column in columns {
        signature.push((
            column.name().as_str().to_string(),
            column.dtype().to_string(),
        ));
    }
    debug_assert_eq!(signature.len(), columns.len());
    signature
}

const fn canonical_f32_bits(value: f32) -> u32 {
    if value.is_nan() {
        return f32::NAN.to_bits();
    }
    if value == 0.0_f32 {
        return 0.0_f32.to_bits();
    }
    value.to_bits()
}

const fn canonical_f64_bits(value: f64) -> u64 {
    if value.is_nan() {
        return f64::NAN.to_bits();
    }
    if value == 0.0_f64 {
        return 0.0_f64.to_bits();
    }
    value.to_bits()
}
