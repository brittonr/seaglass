// Adapter value tests: protocol values map to cells without widening or loss, and bind values
// round-trip back to the protocol representation.

#[cfg(feature = "mysql-rust-adapter")]
#[test]
fn protocol_values_map_to_cells_without_widening() {
    assert_eq!(mysql_cell(mysql::Value::NULL), MysqlCell::Null);
    assert_eq!(
        mysql_cell(mysql::Value::Int(-7)),
        MysqlCell::Int(-7)
    );
    assert_eq!(
        mysql_cell(mysql::Value::UInt(i64::MAX as u64 + 1)),
        MysqlCell::UInt(i64::MAX as u64 + 1)
    );
    assert_eq!(
        mysql_cell(mysql::Value::Float(1.5)),
        MysqlCell::Float(1.5)
    );
    assert_eq!(
        mysql_cell(mysql::Value::Double(-2.25)),
        MysqlCell::Float(-2.25)
    );
    assert_eq!(
        mysql_cell(mysql::Value::Bytes(b"ada".to_vec())),
        MysqlCell::Bytes(b"ada".to_vec())
    );
    let calendar_value = mysql::Value::Date(2024, 3, 4, 5, 6, 7, 8);
    assert_eq!(
        mysql_cell(calendar_value),
        MysqlCell::Calendar(MysqlCalendarValue {
            year: 2024,
            month: 3,
            day: 4,
            hour: 5,
            minute: 6,
            second: 7,
            micros: 8,
        })
    );
    assert_eq!(
        mysql_cell(mysql::Value::Time(false, 1, 2, 3, 4, 5)),
        MysqlCell::Time
    );
}

#[cfg(feature = "mysql-rust-adapter")]
#[test]
fn bind_values_round_trip_through_the_protocol_representation() {
    let cases = [
        (MysqlBindValue::Null, mysql::Value::NULL),
        (MysqlBindValue::Int(-3), mysql::Value::Int(-3)),
        (MysqlBindValue::UInt(9), mysql::Value::UInt(9)),
        (MysqlBindValue::Double(0.5), mysql::Value::Double(0.5)),
        (
            MysqlBindValue::Bytes(b"x".to_vec()),
            mysql::Value::Bytes(b"x".to_vec()),
        ),
    ];
    for (bind, wire) in cases {
        assert_eq!(mysql_bind_value(bind), wire);
    }
}

#[cfg(feature = "mysql-rust-adapter")]
#[test]
fn column_metadata_carries_unsigned_and_binary_flags() {
    let signed = mysql_column_meta(&test_column("n", mysql::consts::ColumnType::MYSQL_TYPE_LONG, None));
    assert!(!signed.is_unsigned);
    assert!(!signed.is_binary);
    let unsigned = mysql_column_meta(&test_column(
        "n",
        mysql::consts::ColumnType::MYSQL_TYPE_LONG,
        Some(mysql::consts::ColumnFlags::UNSIGNED_FLAG),
    ));
    assert!(unsigned.is_unsigned);
    let text = mysql_column_meta(&test_column(
        "b",
        mysql::consts::ColumnType::MYSQL_TYPE_VAR_STRING,
        None,
    ));
    assert!(!text.is_binary);
}

#[cfg(feature = "mysql-rust-adapter")]
fn test_column(
    name: &str,
    column_type: mysql::consts::ColumnType,
    flags: Option<mysql::consts::ColumnFlags>,
) -> mysql::Column {
    let column = mysql::Column::new(column_type).with_name(name.as_bytes());
    match flags {
        Some(flags) => column.with_flags(flags),
        None => column,
    }
}
