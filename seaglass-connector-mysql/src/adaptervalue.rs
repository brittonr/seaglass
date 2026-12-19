/// Character set id the server reports for BINARY, VARBINARY, and BLOB columns.
#[cfg(feature = "mysql-rust-adapter")]
const MYSQL_BINARY_CHARSET: u16 = 63;

#[cfg(feature = "mysql-rust-adapter")]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "the wire type match lists every mapped family and sends the rest to Unsupported"
    )
)]
fn mysql_column_type(column_type: mysql::consts::ColumnType) -> MysqlColumnType {
    use mysql::consts::ColumnType;

    match column_type {
        ColumnType::MYSQL_TYPE_TINY => MysqlColumnType::TinyInt,
        ColumnType::MYSQL_TYPE_SHORT => MysqlColumnType::SmallInt,
        ColumnType::MYSQL_TYPE_INT24 => MysqlColumnType::MediumInt,
        ColumnType::MYSQL_TYPE_LONG => MysqlColumnType::Int,
        ColumnType::MYSQL_TYPE_LONGLONG => MysqlColumnType::BigInt,
        ColumnType::MYSQL_TYPE_YEAR => MysqlColumnType::Year,
        ColumnType::MYSQL_TYPE_FLOAT => MysqlColumnType::Float,
        ColumnType::MYSQL_TYPE_DOUBLE => MysqlColumnType::Double,
        ColumnType::MYSQL_TYPE_DECIMAL | ColumnType::MYSQL_TYPE_NEWDECIMAL => MysqlColumnType::Decimal,
        ColumnType::MYSQL_TYPE_VARCHAR
        | ColumnType::MYSQL_TYPE_VAR_STRING
        | ColumnType::MYSQL_TYPE_STRING
        | ColumnType::MYSQL_TYPE_TINY_BLOB
        | ColumnType::MYSQL_TYPE_MEDIUM_BLOB
        | ColumnType::MYSQL_TYPE_LONG_BLOB
        | ColumnType::MYSQL_TYPE_BLOB
        | ColumnType::MYSQL_TYPE_ENUM
        | ColumnType::MYSQL_TYPE_SET => MysqlColumnType::String,
        ColumnType::MYSQL_TYPE_JSON => MysqlColumnType::Json,
        ColumnType::MYSQL_TYPE_DATE | ColumnType::MYSQL_TYPE_NEWDATE => MysqlColumnType::Date,
        ColumnType::MYSQL_TYPE_DATETIME | ColumnType::MYSQL_TYPE_DATETIME2 => MysqlColumnType::DateTime,
        ColumnType::MYSQL_TYPE_TIMESTAMP | ColumnType::MYSQL_TYPE_TIMESTAMP2 => MysqlColumnType::Timestamp,
        ColumnType::MYSQL_TYPE_TIME | ColumnType::MYSQL_TYPE_TIME2 => MysqlColumnType::Time,
        ColumnType::MYSQL_TYPE_BIT => MysqlColumnType::Bit,
        ColumnType::MYSQL_TYPE_NULL => MysqlColumnType::Null,
        _ => MysqlColumnType::Unsupported,
    }
}

#[cfg(feature = "mysql-rust-adapter")]
fn mysql_column_meta(column: &mysql::Column) -> MysqlColumnMeta {
    MysqlColumnMeta {
        name: column.name_str().into_owned(),
        column_type: mysql_column_type(column.column_type()),
        is_unsigned: column
            .flags()
            .contains(mysql::consts::ColumnFlags::UNSIGNED_FLAG),
        is_binary: column.character_set() == MYSQL_BINARY_CHARSET,
    }
}

#[cfg(feature = "mysql-rust-adapter")]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every protocol value must choose its cell explicitly"
    )
)]
fn mysql_cell(value: mysql::Value) -> MysqlCell {
    match value {
        mysql::Value::NULL => MysqlCell::Null,
        mysql::Value::Bytes(bytes) => MysqlCell::Bytes(bytes),
        mysql::Value::Int(number) => MysqlCell::Int(number),
        mysql::Value::UInt(number) => MysqlCell::UInt(number),
        mysql::Value::Float(number) => MysqlCell::Float(f64::from(number)),
        mysql::Value::Double(number) => MysqlCell::Float(number),
        mysql::Value::Date(year, month, day, hour, minute, second, micros) => {
            MysqlCell::Calendar(MysqlCalendarValue {
                year,
                month,
                day,
                hour,
                minute,
                second,
                micros,
            })
        }
        mysql::Value::Time(..) => MysqlCell::Time,
    }
}

#[cfg(feature = "mysql-rust-adapter")]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every bind value must choose its protocol value explicitly"
    )
)]
fn mysql_bind_value(value: MysqlBindValue) -> mysql::Value {
    match value {
        MysqlBindValue::Null => mysql::Value::NULL,
        MysqlBindValue::Int(number) => mysql::Value::Int(number),
        MysqlBindValue::UInt(number) => mysql::Value::UInt(number),
        MysqlBindValue::Double(number) => mysql::Value::Double(number),
        MysqlBindValue::Bytes(bytes) => mysql::Value::Bytes(bytes),
        MysqlBindValue::Calendar(calendar) => mysql::Value::Date(
            calendar.year,
            calendar.month,
            calendar.day,
            calendar.hour,
            calendar.minute,
            calendar.second,
            calendar.micros,
        ),
    }
}
