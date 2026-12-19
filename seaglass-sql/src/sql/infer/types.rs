/// Convert a Polars `DataType` to the SQL expression type model.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "Polars data type matching is not a const-compatible external API"
    )
)]
fn polars_dtype_to_expr_type(dtype: &polars::prelude::DataType) -> ExprType {
    use polars::prelude::DataType;
    debug_assert!(std::mem::size_of::<DataType>() > 0);
    debug_assert!(std::mem::align_of::<DataType>() > 0);

    match dtype {
        DataType::Boolean => ExprType::Boolean,
        DataType::Int8
        | DataType::Int16
        | DataType::Int32
        | DataType::Int64
        | DataType::Int128
        | DataType::UInt8
        | DataType::UInt16
        | DataType::UInt32
        | DataType::UInt64
        | DataType::UInt128 => ExprType::Integer,
        DataType::Float32 | DataType::Float64 => ExprType::Float,
        DataType::String => ExprType::String,
        DataType::Date => ExprType::Date,
        DataType::Datetime(_, _) => ExprType::DateTime,
        DataType::Null => ExprType::Null,
        _ => ExprType::Unknown,
    }
}

/// Convert a sqlparser data type to the SQL expression type model.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "sqlparser data type matching is not a const-compatible external API"
    )
)]
fn sql_dtype_to_expr_type(dtype: &sqlparser::ast::DataType) -> ExprType {
    match dtype {
        sqlparser::ast::DataType::Boolean | sqlparser::ast::DataType::Bool => ExprType::Boolean,
        sqlparser::ast::DataType::SmallInt(_)
        | sqlparser::ast::DataType::Int(_)
        | sqlparser::ast::DataType::Integer(_)
        | sqlparser::ast::DataType::BigInt(_)
        | sqlparser::ast::DataType::UnsignedInt(_)
        | sqlparser::ast::DataType::UnsignedInteger(_)
        | sqlparser::ast::DataType::UnsignedBigInt(_)
        | sqlparser::ast::DataType::TinyInt(_) => ExprType::Integer,
        sqlparser::ast::DataType::Float(_)
        | sqlparser::ast::DataType::Double
        | sqlparser::ast::DataType::DoublePrecision
        | sqlparser::ast::DataType::Real
        | sqlparser::ast::DataType::Numeric(_)
        | sqlparser::ast::DataType::Decimal(_)
        | sqlparser::ast::DataType::Dec(_) => ExprType::Float,
        sqlparser::ast::DataType::Varchar(_)
        | sqlparser::ast::DataType::Char(_)
        | sqlparser::ast::DataType::Text
        | sqlparser::ast::DataType::String(_) => ExprType::String,
        sqlparser::ast::DataType::Date => ExprType::Date,
        sqlparser::ast::DataType::Timestamp(_, _) | sqlparser::ast::DataType::Datetime(_) => {
            ExprType::DateTime
        }
        _ => ExprType::Unknown,
    }
}
