use polars::prelude::SerReader;

const MAX_PROVIDER_PARQUET_COLUMNS: usize = 256;
const PARQUET_VALUE_OVERHEAD_BYTES: u64 = 64;
const PARQUET_CELL_OVERHEAD_BYTES: u64 = 32;
#[cfg(not(target_arch = "wasm32"))]
const ARROW_IPC_FILE_MAGIC: &[u8; 6] = b"ARROW1";
#[cfg(not(target_arch = "wasm32"))]
const ARROW_IPC_CELL_MIN_BYTES: u64 = 16;

pub(crate) fn decode_provider_dataframe(
    payload: &seaglass_registry_model::DataPlanePayload,
    output_schema: &seaglass_registry_model::TableSchema,
    limits: seaglass_registry_model::AbiLimits,
    role_label: &str,
) -> Result<polars::prelude::DataFrame, crate::executor::ExecutorError> {
    debug_assert!(!role_label.is_empty());
    debug_assert!(limits.max_payload_bytes > 0);
    seaglass_registry_model::validate_data_plane_payload(payload, limits)
        .map_err(|error| crate::executor::ExecutorError::BoundaryViolation(error.message))?;
    let bytes = payload.bytes.as_deref().ok_or_else(|| {
        crate::executor::ExecutorError::BoundaryViolation(format!(
            "provider {role_label} must return bounded inline data"
        ))
    })?;
    if payload.byte_count != super::second::usize_to_u64(bytes.len())?
        || payload.data_hash != blake3::hash(bytes).to_hex().as_str()
    {
        return Err(crate::executor::ExecutorError::BoundaryViolation(format!(
            "provider {role_label} payload size or checksum mismatch"
        )));
    }
    let frame = match payload.format {
        seaglass_registry_model::DataPlaneFormat::Parquet => {
            decode_provider_parquet_bytes(bytes, payload.row_count, limits)?
        }
        seaglass_registry_model::DataPlaneFormat::ArrowIpc => {
            decode_provider_arrow_ipc_bytes(bytes, payload.row_count, limits)?
        }
    };
    validate_decoded_frame(&frame, payload, output_schema, limits, role_label)?;
    Ok(frame)
}

fn validate_decoded_frame(
    frame: &polars::prelude::DataFrame,
    payload: &seaglass_registry_model::DataPlanePayload,
    output_schema: &seaglass_registry_model::TableSchema,
    limits: seaglass_registry_model::AbiLimits,
    role_label: &str,
) -> Result<(), crate::executor::ExecutorError> {
    debug_assert!(!role_label.is_empty());
    debug_assert!(limits.max_payload_bytes > 0);
    let height = super::second::usize_to_u64(frame.height())?;
    let estimated_bytes = super::second::usize_to_u64(frame.estimated_size())?;
    if height > limits.max_rows
        || payload.row_count.is_some_and(|rows| rows != height)
        || estimated_bytes > limits.max_payload_bytes
    {
        return Err(crate::executor::ExecutorError::BoundaryViolation(format!(
            "provider {role_label} decoded rows or bytes exceed host policy or conflict with decoded data"
        )));
    }
    if !output_schema.fields.is_empty()
        && !frame
            .columns()
            .iter()
            .map(|column| column.name().as_str())
            .eq(output_schema.fields.iter().map(|field| field.name.as_str()))
    {
        return Err(crate::executor::ExecutorError::BoundaryViolation(format!(
            "provider {role_label} decoded columns do not match declared output_schema"
        )));
    }
    Ok(())
}

fn estimate_parquet_expansion(
    metadata: &polars_parquet::parquet::metadata::FileMetadata,
) -> Option<u64> {
    debug_assert!(PARQUET_VALUE_OVERHEAD_BYTES > 0);
    debug_assert!(PARQUET_CELL_OVERHEAD_BYTES > 0);
    metadata.row_groups.iter().try_fold(0_u64, |total, group| {
        let rows = u64::try_from(group.num_rows()).ok()?;
        let columns = u64::try_from(group.parquet_columns().len()).ok()?;
        let cells = group
            .parquet_columns()
            .iter()
            .try_fold(0_u64, |size, column| {
                let values = u64::try_from(column.num_values()).ok()?;
                if values < rows {
                    return None;
                }
                let raw = u64::try_from(column.uncompressed_size()).ok()?;
                let encoded = u64::try_from(column.compressed_size()).ok()?;
                let bytes = match column.physical_type() {
                    polars_parquet::parquet::schema::types::PhysicalType::ByteArray => {
                        raw.max(encoded).checked_mul(values.max(1))?
                    }
                    polars_parquet::parquet::schema::types::PhysicalType::FixedLenByteArray(
                        width,
                    ) => raw
                        .max(encoded)
                        .max(values.checked_mul(u64::try_from(width).ok()?)?),
                    polars_parquet::parquet::schema::types::PhysicalType::Boolean
                    | polars_parquet::parquet::schema::types::PhysicalType::Int32
                    | polars_parquet::parquet::schema::types::PhysicalType::Int64
                    | polars_parquet::parquet::schema::types::PhysicalType::Int96
                    | polars_parquet::parquet::schema::types::PhysicalType::Float
                    | polars_parquet::parquet::schema::types::PhysicalType::Double => {
                        raw.max(encoded)
                    }
                };
                size.checked_add(bytes)?
                    .checked_add(values.checked_mul(PARQUET_VALUE_OVERHEAD_BYTES)?)
            })?;
        let claimed = u64::try_from(group.total_byte_size()).ok()?;
        total.checked_add(
            cells.max(claimed).checked_add(
                rows.checked_mul(columns)?
                    .checked_mul(PARQUET_CELL_OVERHEAD_BYTES)?,
            )?,
        )
    })
}

fn decode_provider_parquet_bytes(
    bytes: &[u8],
    declared_rows: Option<u64>,
    limits: seaglass_registry_model::AbiLimits,
) -> Result<polars::prelude::DataFrame, crate::executor::ExecutorError> {
    debug_assert!(MAX_PROVIDER_PARQUET_COLUMNS > 0);
    debug_assert!(limits.max_payload_bytes > 0);
    let mut reader = polars::prelude::ParquetReader::new(std::io::Cursor::new(bytes));
    let metadata = reader.get_metadata().map_err(|error| {
        crate::executor::ExecutorError::DataLoading(format!("provider Parquet metadata: {error}"))
    })?;
    // Variable-width Parquet pages can repeat dictionary entries or delta
    // prefixes many times. Footer uncompressed sizes alone do not bound the
    // decoded strings; conservatively charge each encoded byte for every
    // logical value in that column. Fixed-width RLE values instead have a
    // bounded per-value cost. Check the estimate *before* Polars allocates.
    let expanded = estimate_parquet_expansion(metadata.as_ref());
    let num_rows = super::second::usize_to_u64(metadata.num_rows)?;
    if num_rows > limits.max_rows
        || declared_rows.is_some_and(|rows| rows != num_rows)
        || expanded.is_none_or(|size| size > limits.max_payload_bytes)
    {
        return Err(crate::executor::ExecutorError::BoundaryViolation(
            "provider Parquet declared rows or decoded expansion exceed host policy".into(),
        ));
    }
    let schema = reader.schema().map_err(|error| {
        crate::executor::ExecutorError::DataLoading(format!("provider Parquet schema: {error}"))
    })?;
    if schema.len() > MAX_PROVIDER_PARQUET_COLUMNS {
        return Err(crate::executor::ExecutorError::BoundaryViolation(
            "provider Parquet schema exceeds host width budget".into(),
        ));
    }
    reader.finish().map_err(|error| {
        crate::executor::ExecutorError::DataLoading(format!("provider Parquet payload: {error}"))
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn decode_provider_arrow_ipc_bytes(
    bytes: &[u8],
    declared_rows: Option<u64>,
    limits: seaglass_registry_model::AbiLimits,
) -> Result<polars::prelude::DataFrame, crate::executor::ExecutorError> {
    debug_assert!(ARROW_IPC_CELL_MIN_BYTES > 0);
    debug_assert!(limits.max_payload_bytes > 0);
    if bytes.len() < ARROW_IPC_FILE_MAGIC.len() || !bytes.starts_with(ARROW_IPC_FILE_MAGIC) {
        return Err(crate::executor::ExecutorError::BoundaryViolation(
            "provider Arrow IPC payload missing ARROW1 file magic".into(),
        ));
    }
    if super::second::usize_to_u64(bytes.len())? > limits.max_payload_bytes {
        return Err(crate::executor::ExecutorError::BoundaryViolation(
            "provider Arrow IPC payload exceeds host max_payload_bytes".into(),
        ));
    }
    if declared_rows.is_some_and(|rows| rows > limits.max_rows) {
        return Err(crate::executor::ExecutorError::BoundaryViolation(
            "provider Arrow IPC declared rows exceed host max_rows".into(),
        ));
    }
    let mut reader = polars::prelude::IpcReader::new(std::io::Cursor::new(bytes));
    let schema = reader.schema().map_err(|error| {
        crate::executor::ExecutorError::DataLoading(format!("provider Arrow IPC schema: {error}"))
    })?;
    if schema.len() > MAX_PROVIDER_PARQUET_COLUMNS {
        return Err(crate::executor::ExecutorError::BoundaryViolation(
            "provider Arrow IPC schema exceeds host width budget".into(),
        ));
    }
    // Bound Arrow IPC allocation by checking declared row_count * width before decode
    // and capping Polars' n_rows at max_rows + 1 so an oversize stream fails closed.
    if let Some(rows) = declared_rows {
        let min_cell_budget = rows
            .checked_mul(super::second::usize_to_u64(schema.len())?)
            .and_then(|cells| cells.checked_mul(ARROW_IPC_CELL_MIN_BYTES));
        if min_cell_budget.is_none_or(|budget| budget > limits.max_payload_bytes) {
            return Err(crate::executor::ExecutorError::BoundaryViolation(
                "provider Arrow IPC declared rows or decoded expansion exceed host policy".into(),
            ));
        }
    }
    let read_cap = usize::try_from(limits.max_rows.saturating_add(1)).map_err(|_| {
        crate::executor::ExecutorError::BoundaryViolation(
            "provider Arrow IPC max_rows exceeds platform addressable bound".into(),
        )
    })?;
    reader
        .with_n_rows(Some(read_cap))
        .finish()
        .map_err(|error| {
            crate::executor::ExecutorError::DataLoading(format!(
                "provider Arrow IPC payload: {error}"
            ))
        })
}

#[cfg(target_arch = "wasm32")]
fn decode_provider_arrow_ipc_bytes(
    _bytes: &[u8],
    _declared_rows: Option<u64>,
    _limits: seaglass_registry_model::AbiLimits,
) -> Result<polars::prelude::DataFrame, crate::executor::ExecutorError> {
    Err(crate::executor::ExecutorError::UnsupportedFormat(
        "Arrow IPC provider data plane is not supported in the web build; use parquet".into(),
    ))
}
