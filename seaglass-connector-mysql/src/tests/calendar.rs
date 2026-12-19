// Type mapping and calendar-value tests: the mapped type comes from column metadata only,
// boolean columns are opt-in, and zero dates are refused unless the request maps them.

fn read_options(boolean_columns: &[&str], zero_dates: MysqlZeroDates) -> MysqlReadOptions {
    MysqlReadOptions {
        boolean_columns: boolean_columns.iter().map(ToString::to_string).collect(),
        zero_dates,
    }
}

fn mapped(owner: &MysqlColumnMeta, options: &MysqlReadOptions) -> RegistryResult<MysqlMappedType> {
    mysql_mapped_type("mysql test", owner, options)
}

#[test]
fn integer_affinities_map_to_int64_and_unsigned_bigint_to_uint64() {
    let options = read_options(&[], MysqlZeroDates::Error);
    for column_type in [
        MysqlColumnType::TinyInt,
        MysqlColumnType::SmallInt,
        MysqlColumnType::MediumInt,
        MysqlColumnType::Int,
        MysqlColumnType::BigInt,
        MysqlColumnType::Year,
    ] {
        assert_eq!(
            mapped(&column("n", column_type), &options).expect("signed integer maps"),
            MysqlMappedType::Int64,
            "{} must map to Int64",
            mysql_column_type_label(column_type)
        );
    }
    let unsigned = MysqlColumnMeta {
        is_unsigned: true,
        ..column("n", MysqlColumnType::BigInt)
    };
    assert_eq!(
        mapped(&unsigned, &options).expect("unsigned bigint maps"),
        MysqlMappedType::UInt64
    );
    let unsigned_int = MysqlColumnMeta {
        is_unsigned: true,
        ..column("n", MysqlColumnType::Int)
    };
    assert_eq!(
        mapped(&unsigned_int, &options).expect("unsigned int stays Int64"),
        MysqlMappedType::Int64
    );
}

#[test]
fn boolean_columns_are_opt_in_and_must_name_integer_columns() {
    let options = read_options(&["flag"], MysqlZeroDates::Error);
    assert_eq!(
        mapped(&column("flag", MysqlColumnType::TinyInt), &options).expect("integer flag maps"),
        MysqlMappedType::Boolean
    );
    assert_eq!(
        mapped(&column("other", MysqlColumnType::TinyInt), &options).expect("unnamed stays integer"),
        MysqlMappedType::Int64
    );
    let error = mapped(&column("flag", MysqlColumnType::String), &options)
        .expect_err("text column cannot be declared boolean");
    assert!(
        error.to_string().contains("boolean_columns"),
        "unexpected diagnostic: {error}"
    );
}

#[test]
fn temporal_and_text_affinities_map_without_widening() {
    let options = read_options(&[], MysqlZeroDates::Error);
    for (column_type, expected) in [
        (MysqlColumnType::Float, MysqlMappedType::Float64),
        (MysqlColumnType::Double, MysqlMappedType::Float64),
        (MysqlColumnType::Decimal, MysqlMappedType::Utf8),
        (MysqlColumnType::String, MysqlMappedType::Utf8),
        (MysqlColumnType::Json, MysqlMappedType::Utf8),
        (MysqlColumnType::Date, MysqlMappedType::Date),
        (MysqlColumnType::DateTime, MysqlMappedType::DateTime),
        (MysqlColumnType::Timestamp, MysqlMappedType::DateTimeUtc),
    ] {
        assert_eq!(
            mapped(&column("c", column_type), &options).expect("affinity maps"),
            expected,
            "{} must map to {}",
            mysql_column_type_label(column_type),
            expected.label()
        );
    }
    let binary = MysqlColumnMeta {
        is_binary: true,
        ..column("c", MysqlColumnType::String)
    };
    assert_eq!(
        mapped(&binary, &options).expect("binary string maps"),
        MysqlMappedType::Binary
    );
    for refused in [MysqlColumnType::Bit, MysqlColumnType::Unsupported] {
        assert!(
            mapped(&column("c", refused), &options).is_err(),
            "{} must be refused",
            mysql_column_type_label(refused)
        );
    }
}

fn dated_result(day: u8) -> MysqlResultSet {
    let mut value = calendar(2024, 3, day);
    value.hour = 7;
    value.minute = 30;
    MysqlResultSet {
        columns: vec![column("id", MysqlColumnType::Int), column("d", MysqlColumnType::Date)],
        rows: vec![vec![MysqlCell::Int(1), MysqlCell::Calendar(value)]],
    }
}

#[test]
fn date_and_datetime_columns_read_as_temporal_payload_types() {
    let client = FakeMysqlClient {
        tables: vec![table_facts(TEST_TABLE, "InnoDB", &["id", "d"])],
        result: Some(dated_result(4)),
        ..FakeMysqlClient::default()
    };
    client.calls.borrow_mut().clear();
    let response = provider(client)
        .source(&table_request(TEST_TABLE))
        .expect("date read");
    assert_eq!(response.output.format, DataPlaneFormat::Parquet);
    assert_eq!(response.output.row_count, Some(1));
    let frame = decode_payload(&response.output);
    assert_eq!(frame.column("d").expect("date column").dtype(), &polars::prelude::DataType::Date);
    assert_eq!(
        frame.column("id").expect("id column").dtype(),
        &polars::prelude::DataType::Int64
    );
}

#[test]
fn zero_dates_are_refused_by_default_and_become_null_when_opted_in() {
    let zero = MysqlResultSet {
        columns: vec![column("d", MysqlColumnType::Date)],
        rows: vec![vec![MysqlCell::Calendar(calendar(0, 0, 0))]],
    };
    let refused = provider(FakeMysqlClient {
        tables: vec![table_facts(TEST_TABLE, "InnoDB", &["d"])],
        result: Some(zero.clone()),
        ..FakeMysqlClient::default()
    })
    .source(&table_request(TEST_TABLE))
    .expect_err("zero date must be refused");
    assert!(
        refused.to_string().contains("zero or invalid date"),
        "unexpected diagnostic: {refused}"
    );

    let response = provider(FakeMysqlClient {
        tables: vec![table_facts(TEST_TABLE, "InnoDB", &["d"])],
        result: Some(zero),
        ..FakeMysqlClient::default()
    })
    .source(&source_request(target_params(&[
        (MYSQL_TABLE_PARAM, param(TEST_TABLE)),
        (MYSQL_ZERO_DATES_PARAM, param(MYSQL_ZERO_DATES_NULL)),
    ])))
    .expect("zero date mapped to null");
    let frame = decode_payload(&response.output);
    assert_eq!(frame.height(), 1);
    assert!(frame.column("d").expect("date column").is_null().all());
}
