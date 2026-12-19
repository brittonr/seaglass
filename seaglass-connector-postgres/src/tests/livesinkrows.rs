// Row generators for the default-off live sink tests. Rows are generated at
// test time and cover nulls, non-finite and signed-zero floats, 64-bit integer
// extremes, and non-ASCII text.

#[cfg(feature = "postgres-rust-adapter")]
fn postgres_live_ratios() -> [PostgresRowValue; 8] {
    [
        PostgresRowValue::F64(f64::NAN),
        PostgresRowValue::F64(f64::INFINITY),
        PostgresRowValue::F64(f64::NEG_INFINITY),
        PostgresRowValue::F64(-0.0),
        PostgresRowValue::F64(0.1 + 0.2),
        PostgresRowValue::F64(f64::MIN_POSITIVE),
        PostgresRowValue::F64(1.0e308),
        PostgresRowValue::Null,
    ]
}

#[cfg(feature = "postgres-rust-adapter")]
fn postgres_live_labels() -> [PostgresRowValue; 7] {
    [
        PostgresRowValue::String(String::new()),
        PostgresRowValue::String("héllo wörld".to_string()),
        PostgresRowValue::String("日本語テキスト".to_string()),
        PostgresRowValue::String("emoji 🦀🐘".to_string()),
        PostgresRowValue::String("tab\tquote'\"back\\slash".to_string()),
        PostgresRowValue::String("ascii".to_string()),
        PostgresRowValue::Null,
    ]
}

#[cfg(feature = "postgres-rust-adapter")]
fn postgres_live_rows(
    schema: TableSchema,
    rows: Vec<PostgresMaterializedRow>,
) -> Result<PostgresMaterializedRows, String> {
    let row_count = u64::try_from(rows.len()).map_err(|error| error.to_string())?;
    assert!(rows.iter().all(|row| row.values.len() == schema.fields.len()));
    assert!(row_count > 0);
    Ok(PostgresMaterializedRows {
        schema_hash: postgres_schema_hash(&schema).map_err(|error| error.to_string())?,
        schema,
        rows,
        row_count,
        data_hash: hash_redacted(&format!("live-generated:{row_count}")),
    })
}

/// Columns: id bigint, big bigint, ratio double precision, flag boolean, label text.
#[cfg(feature = "postgres-rust-adapter")]
fn postgres_live_native_rows(row_count: usize) -> Result<PostgresMaterializedRows, String> {
    let schema = TableSchema {
        fields: vec![
            postgres_sink_field("id", AbiDataType::Int64),
            postgres_sink_field("big", AbiDataType::Int64),
            postgres_sink_field("ratio", AbiDataType::Float64),
            postgres_sink_field("flag", AbiDataType::Boolean),
            postgres_sink_field("label", AbiDataType::Utf8),
        ],
    };
    let bigs = [
        PostgresRowValue::I64(i64::MIN),
        PostgresRowValue::I64(i64::MAX),
        PostgresRowValue::I64(0),
        PostgresRowValue::I64(-1),
        PostgresRowValue::I64(9_007_199_254_740_993),
        PostgresRowValue::Null,
    ];
    let flags = [
        PostgresRowValue::Bool(true),
        PostgresRowValue::Bool(false),
        PostgresRowValue::Null,
    ];
    let ratios = postgres_live_ratios();
    let labels = postgres_live_labels();
    let values = bigs
        .iter()
        .cycle()
        .zip(ratios.iter().cycle())
        .zip(flags.iter().cycle())
        .zip(labels.iter().cycle());
    let rows = (0_i64..)
        .zip(values)
        .take(row_count)
        .map(
            |(id, (((big, ratio), flag), label))| PostgresMaterializedRow {
                values: vec![
                    PostgresRowValue::I64(id),
                    big.clone(),
                    ratio.clone(),
                    flag.clone(),
                    label.clone(),
                ],
            },
        )
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), row_count);
    assert_eq!(schema.fields.len(), 5);
    postgres_live_rows(schema, rows)
}

/// Columns: id bigint, small integer, label varchar(64), day date,
/// seen_at timestamptz, clock time, ratio double precision.
#[cfg(feature = "postgres-rust-adapter")]
fn postgres_live_mixed_rows(row_count: usize) -> Result<PostgresMaterializedRows, String> {
    let schema = TableSchema {
        fields: vec![
            postgres_sink_field("id", AbiDataType::Int64),
            postgres_sink_field("small", AbiDataType::Int64),
            postgres_sink_field("label", AbiDataType::Utf8),
            postgres_sink_field("day", AbiDataType::Date),
            postgres_sink_field("seen_at", AbiDataType::DateTime),
            postgres_sink_field("clock", AbiDataType::Time),
            postgres_sink_field("ratio", AbiDataType::Float64),
        ],
    };
    let smalls = [
        PostgresRowValue::I64(i64::from(i32::MIN)),
        PostgresRowValue::I64(i64::from(i32::MAX)),
        PostgresRowValue::I64(0),
        PostgresRowValue::Null,
    ];
    let text = |value: &str| PostgresRowValue::String(value.to_string());
    let days = [
        text("2026-05-12"),
        text("1970-01-01"),
        text("0001-01-01"),
        PostgresRowValue::Null,
    ];
    let instants = [
        text("2026-05-12T00:30:00Z"),
        text("2026-05-12T00:15:00+05:00"),
        text("1999-12-31 23:59:59.999999+00"),
        PostgresRowValue::Null,
        text("2026-05-12T00:59:59.5-03:30"),
    ];
    let clocks = [
        text("00:00:00"),
        text("23:59:59.999999"),
        text("12:34:56.5"),
        PostgresRowValue::Null,
    ];
    let ratios = postgres_live_ratios();
    let labels = postgres_live_labels();
    let values = smalls
        .iter()
        .cycle()
        .zip(labels.iter().cycle())
        .zip(days.iter().cycle())
        .zip(instants.iter().cycle())
        .zip(clocks.iter().cycle())
        .zip(ratios.iter().cycle());
    let rows = (0_i64..)
        .zip(values)
        .take(row_count)
        .map(
            |(id, (((((small, label), day), instant), clock), ratio))| PostgresMaterializedRow {
                values: vec![
                    PostgresRowValue::I64(id),
                    small.clone(),
                    label.clone(),
                    day.clone(),
                    instant.clone(),
                    clock.clone(),
                    ratio.clone(),
                ],
            },
        )
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), row_count);
    assert_eq!(schema.fields.len(), 7);
    postgres_live_rows(schema, rows)
}
