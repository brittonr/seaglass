pub(crate) fn materialize_postgres_rows(
    input: &DataPlanePayload,
    limits: AbiLimits,
) -> RegistryResult<PostgresMaterializedRows> {
    let bytes = input.bytes.as_ref().ok_or_else(|| {
        local_endpoint_failed(
            "postgres row codec",
            "Postgres sink requires inline bounded payload bytes",
        )
    })?;
    let actual_bytes = u64::try_from(bytes.len())
        .map_err(|error| local_endpoint_failed("postgres row codec", error.to_string()))?;
    if actual_bytes != input.byte_count {
        return Err(local_endpoint_denied(
            "postgres row codec",
            "Postgres payload byte count does not match inline bytes",
        ));
    }
    if input.byte_count > limits.max_payload_bytes {
        return Err(local_endpoint_denied(
            "postgres row codec",
            "Postgres payload exceeds sink byte limit",
        ));
    }
    let envelope: PostgresRowEnvelope = serde_json::from_slice(bytes)
        .map_err(|error| local_endpoint_failed("postgres row codec", error.to_string()))?;
    validate_postgres_row_schema(&envelope.schema)?;
    let schema_hash = postgres_schema_hash(&envelope.schema)?;
    if input.schema_hash != schema_hash {
        return Err(local_endpoint_denied(
            "postgres row codec",
            "Postgres payload schema hash does not match row envelope",
        ));
    }
    let row_count = u64::try_from(envelope.rows.len()).map_err(|error| {
        local_endpoint_failed("postgres row codec", format!("row count overflow: {error}"))
    })?;
    if row_count > limits.max_rows {
        return Err(local_endpoint_denied(
            "postgres row codec",
            "Postgres payload exceeds sink row limit",
        ));
    }
    if input
        .row_count
        .is_some_and(|declared| declared != row_count)
    {
        return Err(local_endpoint_denied(
            "postgres row codec",
            "Postgres payload row count does not match row envelope",
        ));
    }
    let mut rows = Vec::with_capacity(envelope.rows.len());
    for row in envelope.rows {
        rows.push(materialize_postgres_row(&envelope.schema, row)?);
    }
    debug_assert_eq!(u64::try_from(rows.len()), Ok(row_count));
    debug_assert!(!envelope.schema.fields.is_empty());
    Ok(PostgresMaterializedRows {
        schema: envelope.schema,
        rows,
        row_count,
        schema_hash,
        data_hash: input.data_hash.clone(),
    })
}

pub(crate) fn validate_postgres_row_schema(schema: &TableSchema) -> RegistryResult<()> {
    if schema.fields.is_empty() {
        return Err(local_endpoint_denied(
            "postgres row codec",
            "Postgres sink schema must include at least one column",
        ));
    }
    let mut names = std::collections::HashSet::new();
    for field in &schema.fields {
        validate_postgres_identifier!("postgres row codec", &field.name)?;
        if !names.insert(field.name.as_str()) {
            return Err(local_endpoint_denied(
                "postgres row codec",
                "Postgres sink schema contains duplicate columns",
            ));
        }
        postgres_column_type(&field.data_type)?;
    }
    debug_assert_eq!(names.len(), schema.fields.len());
    debug_assert!(schema.fields.iter().all(|field| !field.name.is_empty()));
    Ok(())
}

pub(crate) fn materialize_postgres_row(
    schema: &TableSchema,
    row: std::collections::BTreeMap<String, AbiValue>,
) -> RegistryResult<PostgresMaterializedRow> {
    if row.len() != schema.fields.len() {
        return Err(local_endpoint_denied(
            "postgres row codec",
            "Postgres row columns do not match schema",
        ));
    }
    let mut values = Vec::with_capacity(schema.fields.len());
    for field in &schema.fields {
        let value = row.get(&field.name).ok_or_else(|| {
            local_endpoint_denied(
                "postgres row codec",
                "Postgres row is missing a schema column",
            )
        })?;
        values.push(materialize_postgres_value(field, value)?);
    }
    for key in row.keys() {
        if !schema.fields.iter().any(|field| field.name == *key) {
            return Err(local_endpoint_denied(
                "postgres row codec",
                "Postgres row contains an extra column",
            ));
        }
    }
    debug_assert_eq!(values.len(), schema.fields.len());
    debug_assert_eq!(row.len(), schema.fields.len());
    Ok(PostgresMaterializedRow { values })
}

fn materialize_postgres_value(
    field: &FieldSchema,
    value: &AbiValue,
) -> RegistryResult<PostgresRowValue> {
    match (value, &field.data_type) {
        (AbiValue::Null, _) if field.nullable => Ok(PostgresRowValue::Null),
        (AbiValue::Null, _) => Err(local_endpoint_denied(
            "postgres row codec",
            "Postgres row contains null for a non-nullable column",
        )),
        (AbiValue::Bool(value), AbiDataType::Boolean) => Ok(PostgresRowValue::Bool(*value)),
        (AbiValue::I64(value), AbiDataType::Int64) => Ok(PostgresRowValue::I64(*value)),
        (AbiValue::F64(value), AbiDataType::Float64) if value.is_finite() => {
            Ok(PostgresRowValue::F64(*value))
        }
        (
            AbiValue::String(value),
            AbiDataType::Utf8 | AbiDataType::Date | AbiDataType::DateTime | AbiDataType::Time,
        ) => {
            validate_postgres_string_cell(value)?;
            Ok(PostgresRowValue::String(value.clone()))
        }
        _ => Err(local_endpoint_denied(
            "postgres row codec",
            "Postgres row value does not match supported schema type",
        )),
    }
}

fn validate_postgres_string_cell(value: &str) -> RegistryResult<()> {
    if value.len() <= POSTGRES_MAX_STRING_CELL_BYTES && !has_secret_shaped_material(value) {
        Ok(())
    } else {
        Err(local_endpoint_denied(
            "postgres row codec",
            "Postgres string cell is too large or secret-shaped",
        ))
    }
}

pub(crate) fn postgres_schema_hash(schema: &TableSchema) -> RegistryResult<String> {
    serde_json::to_string(schema)
        .map(|value| hash_redacted(&value))
        .map_err(|error| local_endpoint_failed("postgres row codec", error.to_string()))
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "unsupported ABI types construct an owned registry denial"
    )
)]
fn postgres_column_type(data_type: &AbiDataType) -> RegistryResult<&'static str> {
    match data_type {
        AbiDataType::Utf8 => Ok("text"),
        AbiDataType::Int64 => Ok("bigint"),
        AbiDataType::Float64 => Ok("double precision"),
        AbiDataType::Boolean => Ok("boolean"),
        AbiDataType::Date => Ok("date"),
        AbiDataType::DateTime => Ok("timestamptz"),
        AbiDataType::Time => Ok("time"),
        _ => Err(local_endpoint_denied(
            "postgres row codec",
            "Postgres sink row codec supports only scalar SQL-safe column types",
        )),
    }
}
