/// Typed, bounded result of a MySQL source read.
#[derive(Debug, Clone)]
struct MysqlSourceTable {
    bytes: Vec<u8>,
    schema: TableSchema,
    row_count: u64,
}

/// Decoded-size charge for a NULL, numeric, or calendar cell.
const MYSQL_FIXED_CELL_BYTES: u64 = 8;

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every cell kind must state its decoded-size charge"
    )
)]
fn mysql_cell_bytes(cell: &MysqlCell) -> RegistryResult<u64> {
    match cell {
        MysqlCell::Bytes(bytes) => u64::try_from(bytes.len())
            .map_err(|error| local_endpoint_failed(MYSQL_SOURCE_FUNCTION, error)),
        MysqlCell::Null
        | MysqlCell::Int(_)
        | MysqlCell::UInt(_)
        | MysqlCell::Float(_)
        | MysqlCell::Calendar(_)
        | MysqlCell::Time => Ok(MYSQL_FIXED_CELL_BYTES),
    }
}

/// Refuse a result over the row or decoded-byte budget before mapping it.
fn check_mysql_result_budget(result: &MysqlResultSet, limits: AbiLimits) -> RegistryResult<()> {
    let row_count = u64::try_from(result.rows.len())
        .map_err(|error| local_endpoint_failed(MYSQL_SOURCE_FUNCTION, error))?;
    if row_count > limits.max_rows {
        return Err(local_endpoint_denied(
            MYSQL_SOURCE_FUNCTION,
            "MySQL result exceeds the payload row limit",
        ));
    }
    let mut decoded_bytes = 0_u64;
    for cell in result.rows.iter().flatten() {
        decoded_bytes = decoded_bytes.saturating_add(mysql_cell_bytes(cell)?);
    }
    if decoded_bytes > limits.max_payload_bytes {
        return Err(local_endpoint_denied(
            MYSQL_SOURCE_FUNCTION,
            "MySQL result exceeds the decoded payload byte limit",
        ));
    }
    debug_assert!(row_count <= limits.max_rows);
    Ok(())
}

/// Map every column, then encode one Parquet payload; any refusal returns no payload.
fn encode_mysql_result(
    plan: &MysqlSourcePlan,
    result: MysqlResultSet,
) -> RegistryResult<MysqlSourceTable> {
    check_mysql_result_budget(&result, plan.limits)?;
    let width = result.columns.len();
    if width == 0 || width > MYSQL_MAX_COLUMNS {
        return Err(local_endpoint_denied(
            MYSQL_SOURCE_FUNCTION,
            "MySQL result must have between 1 and 256 columns",
        ));
    }
    let has_repeat = result.columns.iter().enumerate().any(|(index, column)| {
        result.columns[..index]
            .iter()
            .any(|earlier| earlier.name == column.name)
    });
    if has_repeat {
        return Err(local_endpoint_denied(
            MYSQL_SOURCE_FUNCTION,
            "MySQL result repeats a column name; alias it in the query",
        ));
    }
    let owner = plan.shape.diagnostic_owner();
    if let Some(unknown) = plan.options.boolean_columns.iter().find(|name| {
        !result
            .columns
            .iter()
            .any(|column| column.name.eq_ignore_ascii_case(name))
    }) {
        return Err(local_endpoint_denied(
            MYSQL_SOURCE_FUNCTION,
            format!("boolean_columns names {unknown}, which is not a result column"),
        ));
    }
    let mut polars_columns = Vec::with_capacity(width);
    let mut fields = Vec::with_capacity(width);
    for (index, column) in result.columns.iter().enumerate() {
        let mapped = mysql_mapped_type(&owner, column, &plan.options)?;
        let context = MysqlCellContext {
            owner: &owner,
            column,
            mapped,
            zero_dates: plan.options.zero_dates,
        };
        polars_columns.push(mysql_column_to_polars(context, &result.rows, index)?);
        fields.push(FieldSchema {
            name: column.name.clone(),
            data_type: mapped.abi(),
            nullable: true,
        });
    }
    let height = result.rows.len();
    let mut frame = polars::prelude::DataFrame::new(height, polars_columns)
        .map_err(|error| local_endpoint_failed(MYSQL_SOURCE_FUNCTION, error))?;
    let mut bytes = Vec::new();
    polars_io::prelude::ParquetWriter::new(&mut bytes)
        .with_compression(polars_io::prelude::ParquetCompression::Snappy)
        .finish(&mut frame)
        .map_err(|error| local_endpoint_failed(MYSQL_SOURCE_FUNCTION, error))?;
    debug_assert_eq!(fields.len(), width);
    Ok(MysqlSourceTable {
        bytes,
        schema: TableSchema { fields },
        row_count: u64::try_from(height)
            .map_err(|error| local_endpoint_failed(MYSQL_SOURCE_FUNCTION, error))?,
    })
}

fn mysql_source_response(
    request: &SourceRequest,
    plan: &MysqlSourcePlan,
    table: MysqlSourceTable,
) -> RegistryResult<SourceResponse> {
    debug_assert!(!table.schema.fields.is_empty());
    debug_assert_eq!(request.endpoint, MYSQL_SOURCE_ENDPOINT);
    let schema_hash = mysql_schema_hash(MYSQL_SOURCE_FUNCTION, &table.schema)?;
    let target = plan.target.as_request();
    let payload = local_payload(
        DataPlaneFormat::Parquet,
        table.bytes,
        MYSQL_SOURCE_ARTIFACT,
        schema_hash,
        Some(table.row_count),
    );
    validate_data_plane_payload(&payload, plan.limits)
        .map_err(|error| local_endpoint_denied(MYSQL_SOURCE_FUNCTION, error.message))?;
    let mut receipt = local_endpoint_receipt(
        request,
        ExecutionMode::SourceRead,
        mysql_source_capabilities(),
        Some(payload.schema_hash.clone()),
        Some(payload.data_hash.clone()),
        None,
        None,
    );
    receipt.endpoint_ref = Some(mysql_receipt_ref(&MysqlReceiptFacts {
        target: &target,
        identity: plan.shape.receipt_identity(),
        schema_hash: &payload.schema_hash,
        row_count: table.row_count,
        byte_count: payload.byte_count,
        write_mode: None,
    }));
    receipt.credential_ref_hash = Some(hash_sensitive_ref_redacted(target.credential_ref));
    Ok(SourceResponse {
        output_schema: table.schema,
        receipt,
        output: payload,
    })
}
