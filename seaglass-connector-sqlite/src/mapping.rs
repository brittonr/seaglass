/// One SQLite value with its runtime storage class.
#[derive(Debug, Clone, PartialEq)]
enum SqliteCell {
    Null,
    Integer(i64),
    Real(f64),
    Text(Vec<u8>),
    Blob(Vec<u8>),
}

/// Largest integer magnitude that converts to `f64` without rounding (2^53).
const LOCAL_SQLITE_MAX_EXACT_F64_INTEGER: i64 = 9_007_199_254_740_992;
/// Decoded-size charge for a NULL or fixed-width numeric cell.
const LOCAL_SQLITE_FIXED_CELL_BYTES: u64 = 8;

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "copying borrowed SQLite text and blob bytes allocates owned buffers"
    )
)]
impl SqliteCell {
    fn from_value(value: rusqlite::types::ValueRef<'_>) -> Self {
        match value {
            rusqlite::types::ValueRef::Null => Self::Null,
            rusqlite::types::ValueRef::Integer(number) => Self::Integer(number),
            rusqlite::types::ValueRef::Real(number) => Self::Real(number),
            rusqlite::types::ValueRef::Text(bytes) => Self::Text(bytes.to_vec()),
            rusqlite::types::ValueRef::Blob(bytes) => Self::Blob(bytes.to_vec()),
        }
    }

    const fn storage_class(&self) -> &'static str {
        match self {
            Self::Null => "NULL",
            Self::Integer(_) => "INTEGER",
            Self::Real(_) => "REAL",
            Self::Text(_) => "TEXT",
            Self::Blob(_) => "BLOB",
        }
    }

    /// Decoded-size charge for this cell; a length beyond `u64` fails the read.
    fn decoded_bytes(&self) -> RegistryResult<u64> {
        match self {
            Self::Null | Self::Integer(_) | Self::Real(_) => Ok(LOCAL_SQLITE_FIXED_CELL_BYTES),
            Self::Text(bytes) | Self::Blob(bytes) => u64::try_from(bytes.len())
                .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SOURCE_FUNCTION, error)),
        }
    }
}

/// SQLite column affinity derived from the declared type (SQLite docs §3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SqliteAffinity {
    Integer,
    Text,
    Blob,
    Real,
    Numeric,
    /// Expression columns and columns declared without a type.
    Untyped,
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every affinity must name its own diagnostic label"
    )
)]
impl SqliteAffinity {
    fn from_declared(declared: Option<&str>) -> Self {
        let upper = declared.unwrap_or_default().trim().to_ascii_uppercase();
        if upper.is_empty() {
            Self::Untyped
        } else if upper.contains("INT") {
            Self::Integer
        } else if ["CHAR", "CLOB", "TEXT"].iter().any(|word| upper.contains(word)) {
            Self::Text
        } else if upper.contains("BLOB") {
            Self::Blob
        } else if ["REAL", "FLOA", "DOUB"].iter().any(|word| upper.contains(word)) {
            Self::Real
        } else {
            Self::Numeric
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Integer => "INTEGER",
            Self::Text => "TEXT",
            Self::Blob => "BLOB",
            Self::Real => "REAL",
            Self::Numeric => "NUMERIC",
            Self::Untyped => "untyped",
        }
    }
}

/// Polars type a SQLite result column maps to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SqliteMappedType {
    Int64,
    Float64,
    Utf8,
    Binary,
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every mapped type must name its own label and ABI type"
    )
)]
impl SqliteMappedType {
    const fn label(self) -> &'static str {
        match self {
            Self::Int64 => "Int64",
            Self::Float64 => "Float64",
            Self::Utf8 => "String",
            Self::Binary => "Binary",
        }
    }

    const fn abi(self) -> AbiDataType {
        match self {
            Self::Int64 => AbiDataType::Int64,
            Self::Float64 => AbiDataType::Float64,
            Self::Utf8 => AbiDataType::Utf8,
            Self::Binary => AbiDataType::Binary,
        }
    }
}

/// One materialized result column before type mapping.
#[derive(Debug, Clone)]
struct SqliteResultColumn {
    name: String,
    affinity: SqliteAffinity,
    as_text: bool,
    cells: Vec<SqliteCell>,
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "slice iteration over owned cells is not const-compatible"
    )
)]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every affinity must choose its mapped type explicitly"
    )
)]
impl SqliteResultColumn {
    fn mapped_type(&self) -> SqliteMappedType {
        if self.as_text {
            return SqliteMappedType::Utf8;
        }
        match self.affinity {
            SqliteAffinity::Integer => SqliteMappedType::Int64,
            SqliteAffinity::Real => SqliteMappedType::Float64,
            SqliteAffinity::Text => SqliteMappedType::Utf8,
            SqliteAffinity::Blob => SqliteMappedType::Binary,
            SqliteAffinity::Numeric => self.numeric_type(),
            SqliteAffinity::Untyped => self.observed_type(),
        }
    }

    /// NUMERIC maps to Int64 only when every non-null value is an integer.
    fn numeric_type(&self) -> SqliteMappedType {
        if self
            .cells
            .iter()
            .any(|cell| matches!(cell, SqliteCell::Real(_)))
        {
            SqliteMappedType::Float64
        } else {
            SqliteMappedType::Int64
        }
    }

    /// Untyped columns take the storage class of their first non-null value.
    fn observed_type(&self) -> SqliteMappedType {
        match self.cells.iter().find(|cell| !matches!(cell, SqliteCell::Null)) {
            Some(SqliteCell::Integer(_)) => self.numeric_type(),
            Some(SqliteCell::Real(_)) => SqliteMappedType::Float64,
            Some(SqliteCell::Blob(_)) => SqliteMappedType::Binary,
            Some(SqliteCell::Text(_) | SqliteCell::Null) | None => SqliteMappedType::Utf8,
        }
    }
}
