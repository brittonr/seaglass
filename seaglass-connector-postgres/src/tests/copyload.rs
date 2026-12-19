#[cfg(feature = "postgres-rust-adapter")]
fn postgres_sink_field(name: &str, data_type: AbiDataType) -> FieldSchema {
    FieldSchema {
        name: name.to_string(),
        data_type,
        nullable: true,
    }
}

#[cfg(feature = "postgres-rust-adapter")]
fn postgres_target_column(name: &str, type_oid: u32) -> PostgresTargetColumn {
    PostgresTargetColumn {
        name: name.to_string(),
        type_oid,
    }
}

#[cfg(feature = "postgres-rust-adapter")]
#[test]
fn postgres_copy_plan_copies_directly_only_when_target_types_are_the_wire_types()
-> Result<(), String> {
    let schema = TableSchema {
        fields: vec![
            postgres_sink_field("id", AbiDataType::Int64),
            postgres_sink_field("ratio", AbiDataType::Float64),
            postgres_sink_field("flag", AbiDataType::Boolean),
            postgres_sink_field("label", AbiDataType::Utf8),
        ],
    };
    let columns = postgres_sink_columns(&schema).map_err(|error| error.to_string())?;
    let layout = PostgresSinkLayout {
        schema: &schema,
        columns: &columns,
    };
    let exact = [
        postgres_target_column("label", postgres::types::Type::TEXT.oid()),
        postgres_target_column("flag", postgres::types::Type::BOOL.oid()),
        postgres_target_column("ratio", postgres::types::Type::FLOAT8.oid()),
        postgres_target_column("id", postgres::types::Type::INT8.oid()),
    ];
    let direct = layout.copy_plan("\"public\".\"people\"", &exact);
    assert_eq!(
        direct.copy_sql,
        "COPY \"public\".\"people\" (\"id\", \"ratio\", \"flag\", \"label\") FROM STDIN (FORMAT binary)"
    );
    assert_eq!(direct.staging, None);

    let mut narrower = exact.to_vec();
    narrower[3] = postgres_target_column("id", postgres::types::Type::INT4.oid());
    let staged = layout.copy_plan("\"public\".\"people\"", &narrower);
    assert_eq!(
        staged.copy_sql,
        "COPY seaglass_sink_stage (\"id\", \"ratio\", \"flag\", \"label\") FROM STDIN (FORMAT binary)"
    );
    let staging = staged
        .staging
        .ok_or_else(|| "an int4 target column must stage".to_string())?;
    assert_eq!(
        staging.create_sql,
        "CREATE TEMPORARY TABLE seaglass_sink_stage (seaglass_stage_ordinal bigint GENERATED ALWAYS AS IDENTITY, \"id\" bigint, \"ratio\" double precision, \"flag\" boolean, \"label\" text) ON COMMIT DROP"
    );
    assert_eq!(
        staging.merge_sql,
        "INSERT INTO \"public\".\"people\" (\"id\", \"ratio\", \"flag\", \"label\") SELECT \"id\", \"ratio\", \"flag\", \"label\" FROM seaglass_sink_stage ORDER BY seaglass_stage_ordinal"
    );
    assert!(
        layout
            .copy_plan("\"public\".\"people\"", &[])
            .staging
            .is_some()
    );
    Ok(())
}

#[cfg(feature = "postgres-rust-adapter")]
#[test]
fn postgres_copy_plan_stages_temporal_columns_as_text_and_casts_on_merge() -> Result<(), String> {
    let schema = TableSchema {
        fields: vec![
            postgres_sink_field("id", AbiDataType::Int64),
            postgres_sink_field("day", AbiDataType::Date),
            postgres_sink_field("seen_at", AbiDataType::DateTime),
            postgres_sink_field("clock", AbiDataType::Time),
        ],
    };
    let columns = postgres_sink_columns(&schema).map_err(|error| error.to_string())?;
    let layout = PostgresSinkLayout {
        schema: &schema,
        columns: &columns,
    };
    let targets = [
        postgres_target_column("id", postgres::types::Type::INT8.oid()),
        postgres_target_column("day", postgres::types::Type::DATE.oid()),
        postgres_target_column("seen_at", postgres::types::Type::TIMESTAMPTZ.oid()),
        postgres_target_column("clock", postgres::types::Type::TIME.oid()),
    ];
    let staging = layout
        .copy_plan("\"public\".\"events\"", &targets)
        .staging
        .ok_or_else(|| "temporal columns must stage".to_string())?;
    assert!(
        staging
            .create_sql
            .contains("\"day\" text, \"seen_at\" text, \"clock\" text")
    );
    assert!(staging.merge_sql.contains(
        "SELECT \"id\", \"day\"::date, \"seen_at\"::timestamptz, \"clock\"::time FROM seaglass_sink_stage"
    ));
    Ok(())
}

#[cfg(feature = "postgres-rust-adapter")]
#[test]
fn postgres_row_cells_bind_one_typed_value_per_column() -> Result<(), String> {
    let schema = TableSchema {
        fields: vec![
            postgres_sink_field("id", AbiDataType::Int64),
            postgres_sink_field("ratio", AbiDataType::Float64),
            postgres_sink_field("flag", AbiDataType::Boolean),
            postgres_sink_field("label", AbiDataType::Utf8),
            postgres_sink_field("day", AbiDataType::Date),
        ],
    };
    let columns = postgres_sink_columns(&schema).map_err(|error| error.to_string())?;
    assert_eq!(
        columns
            .iter()
            .map(|column| column.wire)
            .collect::<Vec<_>>(),
        vec![
            PostgresWireType::Int8,
            PostgresWireType::Float8,
            PostgresWireType::Bool,
            PostgresWireType::Text,
            PostgresWireType::Text,
        ]
    );
    let row = PostgresMaterializedRow {
        values: vec![
            PostgresRowValue::I64(i64::MIN),
            PostgresRowValue::F64(f64::NAN),
            PostgresRowValue::Null,
            PostgresRowValue::String("日本語".to_string()),
            PostgresRowValue::Null,
        ],
    };
    let mut cells = Vec::new();
    postgres_row_cells(&columns, &row, &mut cells).map_err(|error| error.to_string())?;
    assert_eq!(cells.len(), columns.len());
    let short = PostgresMaterializedRow {
        values: vec![PostgresRowValue::I64(1)],
    };
    assert!(postgres_row_cells(&columns, &short, &mut cells).is_err());
    Ok(())
}

#[cfg(feature = "postgres-rust-adapter")]
#[test]
fn postgres_insert_statement_is_one_prepared_statement_per_batch() -> Result<(), String> {
    let schema = TableSchema {
        fields: vec![
            postgres_sink_field("id", AbiDataType::Int64),
            postgres_sink_field("email", AbiDataType::Utf8),
            postgres_sink_field("day", AbiDataType::Date),
        ],
    };
    let write = PostgresWriteShape {
        table: "people",
        write_mode: POSTGRES_WRITE_UPSERT,
        conflict_policy: POSTGRES_CONFLICT_UPSERT,
        transaction_mode: POSTGRES_TRANSACTION_SINGLE,
        conflict: Some(PostgresConflictShape {
            target: "people:id",
            key_columns: vec!["id"],
            action: POSTGRES_CONFLICT_ACTION_NOTHING,
            update_columns: Vec::new(),
        }),
    };
    let sql = postgres_insert_statement("\"public\".\"people\"", &schema, &write)
        .map_err(|error| error.to_string())?;
    assert_eq!(
        sql,
        "INSERT INTO \"public\".\"people\" (\"id\", \"email\", \"day\") VALUES ($1::bigint, $2::text, $3::text::date) ON CONFLICT (\"id\") DO NOTHING"
    );
    // Nulls bind as typed parameters, so every row of a batch shares the statement.
    assert!(!sql.contains("NULL::"));
    Ok(())
}
