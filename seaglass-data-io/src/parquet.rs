//! In-memory Parquet byte source/sink port.
//!
//! This module owns native byte-to-`DataFrame` and `DataFrame`-to-byte
//! Parquet materialization. Path services such as [`crate::source`] and
//! [`crate::sink`] remain filesystem shells that own opening, validating, and
//! atomically writing paths. Route shells and daemon adapters should call this
//! byte port instead of constructing concrete Polars Parquet readers or writers
//! directly.
//!
//! The default write options use Snappy compression, matching the existing
//! path-based Parquet export service and avoiding Polars' Zstd default when the
//! native zstd feature is unavailable. This changes the daemon's previous
//! implicit writer option while preserving Parquet schema/content compatibility.
//! The byte writer does not transform schemas; it clones the provided
//! `DataFrame` only because Polars writers need mutable access for internal
//! rechunking.

use polars::frame::DataFrame;

#[cfg(not(target_arch = "wasm32"))]
use polars::prelude::{ParquetCompression, ParquetReader, ParquetWriter, SerReader};
#[cfg(not(target_arch = "wasm32"))]
use std::io::Cursor;

const WASM_PARQUET_BYTE_PORT_UNSUPPORTED: &str =
    "in-memory Parquet byte read/write is native-only in the current data-IO port";
#[cfg(target_arch = "wasm32")]
const WASM_TARGET: &str = "wasm32";

/// Direction for in-memory Parquet byte-port support checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParquetByteDirection {
    Read,
    Write,
}

/// Platform for in-memory Parquet byte-port support checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParquetBytePlatform {
    Native,
    Wasm,
}

/// Executable support for the in-memory Parquet byte port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParquetBytePortSupport {
    Supported,
    Unsupported { reason: &'static str },
}

impl ParquetBytePortSupport {
    /// Return true when the byte port is executable for the selected target.
    pub fn is_supported(self) -> bool {
        matches!(self, Self::Supported)
    }

    /// Return the static unsupported reason, if the byte port is unavailable.
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "each byte-port support state has a distinct public reason contract"
        )
    )]
    pub fn unsupported_reason(self) -> Option<&'static str> {
        match self {
            Self::Supported => None,
            Self::Unsupported { reason } => Some(reason),
        }
    }
}

/// Explicit Parquet read options for the in-memory byte source.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ParquetReadOptions;

/// Compression selection for in-memory Parquet byte writes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ParquetByteCompression {
    /// Leave compression at Polars' writer default.
    PolarsDefault,
    /// Use Snappy compression, matching the path-based Parquet export service
    /// and the byte-port default.
    #[default]
    Snappy,
    /// Emit uncompressed Parquet bytes.
    Uncompressed,
}

/// Explicit Parquet write options for the in-memory byte sink.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParquetWriteOptions {
    pub compression: ParquetByteCompression,
}

impl Default for ParquetWriteOptions {
    fn default() -> Self {
        Self {
            compression: ParquetByteCompression::Snappy,
        }
    }
}

/// Typed errors returned by the in-memory Parquet byte port.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum ParquetByteError {
    #[error("Parquet byte read failed: {reason}")]
    Read { reason: String },
    #[error("Parquet byte write failed: {reason}")]
    Write { reason: String },
    #[error("Parquet byte port unsupported on {target}: {reason}")]
    UnsupportedTarget {
        target: &'static str,
        reason: &'static str,
    },
}

/// Return target-specific support for the in-memory Parquet byte port.
pub fn parquet_byte_port_support(
    direction: ParquetByteDirection,
    platform: ParquetBytePlatform,
) -> ParquetBytePortSupport {
    match (direction, platform) {
        (ParquetByteDirection::Read, ParquetBytePlatform::Native)
        | (ParquetByteDirection::Write, ParquetBytePlatform::Native) => {
            ParquetBytePortSupport::Supported
        }
        (ParquetByteDirection::Read, ParquetBytePlatform::Wasm)
        | (ParquetByteDirection::Write, ParquetBytePlatform::Wasm) => {
            ParquetBytePortSupport::Unsupported {
                reason: WASM_PARQUET_BYTE_PORT_UNSUPPORTED,
            }
        }
    }
}

/// Read native in-memory Parquet bytes into a `DataFrame`.
#[cfg(not(target_arch = "wasm32"))]
pub fn read_parquet_bytes(
    bytes: &[u8],
    _options: ParquetReadOptions,
) -> Result<DataFrame, ParquetByteError> {
    let cursor = Cursor::new(bytes);
    ParquetReader::new(cursor)
        .finish()
        .map_err(|error| ParquetByteError::Read {
            reason: error.to_string(),
        })
}

/// Return an explicit unsupported error for WASM Parquet byte reads.
#[cfg(target_arch = "wasm32")]
pub fn read_parquet_bytes(
    _bytes: &[u8],
    _options: ParquetReadOptions,
) -> Result<DataFrame, ParquetByteError> {
    Err(unsupported_wasm_error())
}

/// Write a `DataFrame` to native in-memory Parquet bytes.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_parquet_bytes(
    dataframe: &DataFrame,
    options: ParquetWriteOptions,
) -> Result<Vec<u8>, ParquetByteError> {
    let mut dataframe_for_write = dataframe.clone();
    let mut bytes = Vec::new();
    {
        let cursor = Cursor::new(&mut bytes);
        configured_writer(ParquetWriter::new(cursor), options.compression)
            .finish(&mut dataframe_for_write)
            .map_err(|error| ParquetByteError::Write {
                reason: error.to_string(),
            })?;
    }
    Ok(bytes)
}

/// Return an explicit unsupported error for WASM Parquet byte writes.
#[cfg(target_arch = "wasm32")]
pub fn write_parquet_bytes(
    _dataframe: &DataFrame,
    _options: ParquetWriteOptions,
) -> Result<Vec<u8>, ParquetByteError> {
    Err(unsupported_wasm_error())
}

#[cfg(not(target_arch = "wasm32"))]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "Polars writer configuration is a runtime adapter operation"
    )
)]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every compression mode requires an explicit Polars mapping"
    )
)]
fn configured_writer<W: std::io::Write>(
    writer: ParquetWriter<W>,
    compression: ParquetByteCompression,
) -> ParquetWriter<W> {
    match compression {
        ParquetByteCompression::PolarsDefault => writer,
        ParquetByteCompression::Snappy => writer.with_compression(ParquetCompression::Snappy),
        ParquetByteCompression::Uncompressed => {
            writer.with_compression(ParquetCompression::Uncompressed)
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn unsupported_wasm_error() -> ParquetByteError {
    ParquetByteError::UnsupportedTarget {
        target: WASM_TARGET,
        reason: WASM_PARQUET_BYTE_PORT_UNSUPPORTED,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME_COLUMN: &str = "name";
    const COUNT_COLUMN: &str = "count";
    const FIRST_NAME: &str = "alice";
    const SECOND_NAME: &str = "bob";
    const FIRST_COUNT: i64 = 1;
    const SECOND_COUNT: i64 = 2;
    const EXPECTED_ROW_COUNT: usize = 2;
    const EXPECTED_COLUMN_COUNT: usize = 2;
    const PARQUET_MAGIC: &[u8] = b"PAR1";
    const MALFORMED_PARQUET_BYTES: &[u8] = b"not parquet";

    #[cfg(not(target_arch = "wasm32"))]
    fn dataframe_fixture() -> DataFrame {
        polars::df!(
            NAME_COLUMN => [FIRST_NAME, SECOND_NAME],
            COUNT_COLUMN => [FIRST_COUNT, SECOND_COUNT],
        )
        .expect("test DataFrame should be created")
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn assert_expected_shape(dataframe: &DataFrame) {
        assert_eq!(dataframe.height(), EXPECTED_ROW_COUNT);
        assert_eq!(dataframe.width(), EXPECTED_COLUMN_COUNT);
        assert!(dataframe.column(NAME_COLUMN).is_ok());
        assert!(dataframe.column(COUNT_COLUMN).is_ok());
    }

    #[test]
    fn parquet_byte_port_support_reports_native_and_wasm_targets() {
        for direction in [ParquetByteDirection::Read, ParquetByteDirection::Write] {
            assert_eq!(
                parquet_byte_port_support(direction, ParquetBytePlatform::Native),
                ParquetBytePortSupport::Supported
            );
            let wasm_support = parquet_byte_port_support(direction, ParquetBytePlatform::Wasm);
            assert_eq!(
                wasm_support.unsupported_reason(),
                Some(WASM_PARQUET_BYTE_PORT_UNSUPPORTED)
            );
            assert!(!wasm_support.is_supported());
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn write_parquet_bytes_returns_parquet_magic_bytes() {
        let dataframe = dataframe_fixture();

        let bytes = write_parquet_bytes(&dataframe, ParquetWriteOptions::default())
            .expect("Parquet bytes should write");

        assert!(bytes.len() > PARQUET_MAGIC.len());
        assert!(bytes.starts_with(PARQUET_MAGIC));
        assert!(bytes.ends_with(PARQUET_MAGIC));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn read_parquet_bytes_returns_expected_dataframe_shape() {
        let dataframe = dataframe_fixture();
        let bytes = write_parquet_bytes(&dataframe, ParquetWriteOptions::default())
            .expect("fixture Parquet bytes should write");

        let round_tripped =
            read_parquet_bytes(&bytes, ParquetReadOptions).expect("Parquet bytes should read");

        assert_expected_shape(&round_tripped);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn snappy_write_parquet_bytes_round_trips_through_reader() {
        let dataframe = dataframe_fixture();
        let options = ParquetWriteOptions {
            compression: ParquetByteCompression::Snappy,
        };

        let bytes = write_parquet_bytes(&dataframe, options).expect("Snappy bytes should write");
        let round_tripped =
            read_parquet_bytes(&bytes, ParquetReadOptions).expect("Snappy bytes should read");

        assert_expected_shape(&round_tripped);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn read_parquet_bytes_rejects_malformed_parquet_bytes() {
        let error = read_parquet_bytes(MALFORMED_PARQUET_BYTES, ParquetReadOptions)
            .expect_err("malformed Parquet bytes should fail");

        assert!(matches!(error, ParquetByteError::Read { reason } if !reason.is_empty()));
    }

    #[cfg(target_arch = "wasm32")]
    #[test]
    fn wasm_read_and_write_parquet_bytes_fail_explicitly() {
        let read_error = read_parquet_bytes(MALFORMED_PARQUET_BYTES, ParquetReadOptions)
            .expect_err("WASM Parquet reads should fail explicitly");
        assert!(matches!(
            read_error,
            ParquetByteError::UnsupportedTarget { target, reason }
                if target == WASM_TARGET && reason == WASM_PARQUET_BYTE_PORT_UNSUPPORTED
        ));

        let dataframe = DataFrame::empty();
        let write_error = write_parquet_bytes(&dataframe, ParquetWriteOptions::default())
            .expect_err("WASM Parquet writes should fail explicitly");
        assert!(matches!(
            write_error,
            ParquetByteError::UnsupportedTarget { target, reason }
                if target == WASM_TARGET && reason == WASM_PARQUET_BYTE_PORT_UNSUPPORTED
        ));
    }
}
