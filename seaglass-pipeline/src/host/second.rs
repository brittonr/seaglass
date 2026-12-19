use std::io::Write;

#[cfg(not(target_arch = "wasm32"))]
use polars::prelude::SerWriter;

const MAX_DTYPE_NESTING_DEPTH: usize = 64;
const MAX_DTYPE_STACK_ITEMS: usize = 1024;

pub(crate) fn usize_to_u64(value: usize) -> Result<u64, crate::executor::ExecutorError> {
    u64::try_from(value).map_err(|_| {
        crate::executor::ExecutorError::BoundaryViolation(
            "provider numeric size exceeds 64-bit host bound".into(),
        )
    })
}

enum DtypeFrame<'a> {
    Enter(&'a polars::prelude::DataType, usize),
    BuildList,
    BuildStruct(Vec<String>),
}

const fn scalar_polars_dtype_to_abi(
    dtype: &polars::prelude::DataType,
) -> Option<seaglass_registry_model::AbiDataType> {
    match dtype {
        polars::prelude::DataType::String => Some(seaglass_registry_model::AbiDataType::Utf8),
        polars::prelude::DataType::Int8
        | polars::prelude::DataType::Int16
        | polars::prelude::DataType::Int32
        | polars::prelude::DataType::Int64
        | polars::prelude::DataType::UInt8
        | polars::prelude::DataType::UInt16
        | polars::prelude::DataType::UInt32
        | polars::prelude::DataType::UInt64 => Some(seaglass_registry_model::AbiDataType::Int64),
        polars::prelude::DataType::Float32 | polars::prelude::DataType::Float64 => {
            Some(seaglass_registry_model::AbiDataType::Float64)
        }
        polars::prelude::DataType::Boolean => Some(seaglass_registry_model::AbiDataType::Boolean),
        polars::prelude::DataType::Date => Some(seaglass_registry_model::AbiDataType::Date),
        polars::prelude::DataType::Datetime(_, _) => {
            Some(seaglass_registry_model::AbiDataType::DateTime)
        }
        polars::prelude::DataType::Time => Some(seaglass_registry_model::AbiDataType::Time),
        polars::prelude::DataType::Duration(_) => {
            Some(seaglass_registry_model::AbiDataType::Duration)
        }
        polars::prelude::DataType::Binary | polars::prelude::DataType::BinaryOffset => {
            Some(seaglass_registry_model::AbiDataType::Binary)
        }
        polars::prelude::DataType::List(_) | polars::prelude::DataType::Struct(_) => None,
        _ => Some(seaglass_registry_model::AbiDataType::Unknown),
    }
}

struct DtypeProjector<'a> {
    stack: Vec<DtypeFrame<'a>>,
    values: Vec<seaglass_registry_model::AbiDataType>,
}

impl<'a> DtypeProjector<'a> {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "Vec::push is not const-evaluable in stable Rust"
        )
    )]
    fn enter(&mut self, dtype: &'a polars::prelude::DataType, depth: usize) {
        debug_assert!(MAX_DTYPE_NESTING_DEPTH > 0);
        debug_assert!(MAX_DTYPE_STACK_ITEMS > 0);
        if depth >= MAX_DTYPE_NESTING_DEPTH || self.stack.len() >= MAX_DTYPE_STACK_ITEMS {
            self.values
                .push(seaglass_registry_model::AbiDataType::Unknown);
            return;
        }
        if let Some(scalar) = scalar_polars_dtype_to_abi(dtype) {
            self.values.push(scalar);
            return;
        }
        if let polars::prelude::DataType::List(inner) = dtype {
            self.stack.push(DtypeFrame::BuildList);
            self.stack
                .push(DtypeFrame::Enter(inner.as_ref(), depth.saturating_add(1)));
            return;
        }
        if let polars::prelude::DataType::Struct(fields) = dtype {
            let names = fields
                .iter()
                .map(|field| field.name().to_string())
                .collect();
            self.stack.push(DtypeFrame::BuildStruct(names));
            let remaining = MAX_DTYPE_STACK_ITEMS.saturating_sub(self.stack.len());
            self.stack.extend(
                fields
                    .iter()
                    .rev()
                    .take(remaining)
                    .map(|field| DtypeFrame::Enter(field.dtype(), depth.saturating_add(1))),
            );
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "internal iterative work-stack state machine for polars DataType projection"
    )
)]
fn polars_dtype_to_abi(root: &polars::prelude::DataType) -> seaglass_registry_model::AbiDataType {
    debug_assert!(MAX_DTYPE_NESTING_DEPTH > 0);
    let mut projector = DtypeProjector {
        stack: Vec::with_capacity(MAX_DTYPE_NESTING_DEPTH),
        values: Vec::with_capacity(MAX_DTYPE_NESTING_DEPTH),
    };
    projector.stack.push(DtypeFrame::Enter(root, 0));
    while let Some(frame) = projector.stack.pop() {
        match frame {
            DtypeFrame::Enter(dtype, depth) => projector.enter(dtype, depth),
            DtypeFrame::BuildList => {
                let inner = projector
                    .values
                    .pop()
                    .unwrap_or(seaglass_registry_model::AbiDataType::Unknown);
                projector
                    .values
                    .push(seaglass_registry_model::AbiDataType::List(Box::new(inner)));
            }
            DtypeFrame::BuildStruct(names) => {
                let start = projector.values.len().saturating_sub(names.len());
                let field_types: Vec<_> = projector.values.drain(start..).collect();
                let fields = names
                    .into_iter()
                    .zip(field_types)
                    .map(|(name, data_type)| seaglass_registry_model::FieldSchema {
                        name,
                        data_type,
                        nullable: true,
                    })
                    .collect();
                projector
                    .values
                    .push(seaglass_registry_model::AbiDataType::Struct(fields));
            }
        }
    }
    debug_assert_ne!(projector.values.len(), 0);
    projector
        .values
        .pop()
        .unwrap_or(seaglass_registry_model::AbiDataType::Unknown)
}

/// Project a Polars DataFrame schema into the vendor-agnostic ABI `TableSchema`.
pub fn dataframe_to_table_schema(
    df: &polars::prelude::DataFrame,
) -> seaglass_registry_model::TableSchema {
    seaglass_registry_model::TableSchema {
        fields: df
            .columns()
            .iter()
            .map(|column| seaglass_registry_model::FieldSchema {
                name: column.name().to_string(),
                data_type: polars_dtype_to_abi(column.dtype()),
                nullable: column.null_count() > 0,
            })
            .collect(),
    }
}

struct BoundedBytes {
    bytes: Vec<u8>,
    max: usize,
}

impl Write for BoundedBytes {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    fn write(&mut self, chunk: &[u8]) -> std::io::Result<usize> {
        if chunk.len() > self.max.saturating_sub(self.bytes.len()) {
            return Err(std::io::Error::other(
                "provider Parquet output exceeds host byte budget",
            ));
        }
        self.bytes.extend_from_slice(chunk);
        Ok(chunk.len())
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub(crate) fn encode_provider_dataframe(
    output: &polars::prelude::DataFrame,
    format: seaglass_registry_model::DataPlaneFormat,
    max_bytes: usize,
    limits: seaglass_registry_model::AbiLimits,
) -> Result<seaglass_registry_model::DataPlanePayload, crate::executor::ExecutorError> {
    debug_assert!(limits.max_payload_bytes > 0);
    debug_assert!(limits.max_rows > 0 || output.height() == 0);
    let mut encoded = BoundedBytes {
        bytes: Vec::new(),
        max: max_bytes,
    };
    let mut borrowed = output.clone();
    match format {
        seaglass_registry_model::DataPlaneFormat::Parquet => {
            polars::prelude::ParquetWriter::new(&mut encoded)
                .with_compression(polars::prelude::ParquetCompression::Snappy)
                .finish(&mut borrowed)
                .map_err(|error| {
                    crate::executor::ExecutorError::DataLoading(format!(
                        "provider Parquet encoding: {error}"
                    ))
                })?;
        }
        seaglass_registry_model::DataPlaneFormat::ArrowIpc => {
            #[cfg(not(target_arch = "wasm32"))]
            {
                polars::prelude::IpcWriter::new(&mut encoded)
                    .finish(&mut borrowed)
                    .map_err(|error| {
                        crate::executor::ExecutorError::DataLoading(format!(
                            "provider Arrow IPC encoding: {error}"
                        ))
                    })?;
            }
            #[cfg(target_arch = "wasm32")]
            {
                return Err(crate::executor::ExecutorError::UnsupportedFormat(
                    "Arrow IPC provider data plane is not supported in the web build; use parquet"
                        .into(),
                ));
            }
        }
    }
    let bytes = encoded.bytes;
    let payload = seaglass_registry_model::DataPlanePayload {
        format,
        byte_count: usize_to_u64(bytes.len())?,
        row_count: Some(usize_to_u64(output.height())?),
        schema_hash: blake3::hash(format!("{:?}", output.schema()).as_bytes())
            .to_hex()
            .to_string(),
        data_hash: blake3::hash(&bytes).to_hex().to_string(),
        artifact_ref: None,
        bytes: Some(bytes),
    };
    seaglass_registry_model::validate_data_plane_payload(&payload, limits)
        .map_err(|error| crate::executor::ExecutorError::BoundaryViolation(error.message))?;
    Ok(payload)
}
