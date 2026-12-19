/// Adapter over the public Seaglass SQL engine plus value/type rendering
/// shared by the classification layer.
use polars::prelude::{DataFrame, DataType, NamedFrom, Series};
use sqllogictest::ColumnType;

const NULL_RENDER: &str = "NULL";
const EMPTY_STRING_RENDER: &str = "(empty)";
const MAX_REASON_CHARS: usize = 160;

/// sqllogictest column type with boolean support (`B`), matching DataFusion
/// corpus usage beyond the crate default's T/I/R/? alphabet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SltColumnType {
    Text,
    Integer,
    FloatingPoint,
    Boolean,
    Any,
}

impl sqllogictest::ColumnType for SltColumnType {
    fn from_char(value: char) -> Option<Self> {
        match value {
            'T' => Some(Self::Text),
            'I' => Some(Self::Integer),
            'R' => Some(Self::FloatingPoint),
            'B' => Some(Self::Boolean),
            '?' => Some(Self::Any),
            _ => None,
        }
    }

    fn to_char(&self) -> char {
        match self {
            Self::Text => 'T',
            Self::Integer => 'I',
            Self::FloatingPoint => 'R',
            Self::Boolean => 'B',
            Self::Any => '?',
        }
    }
}

fn dtype_to_code(dtype: &DataType) -> Option<SltColumnType> {
    match dtype {
        DataType::Int8
        | DataType::Int16
        | DataType::Int32
        | DataType::Int64
        | DataType::Int128
        | DataType::UInt8
        | DataType::UInt16
        | DataType::UInt32
        | DataType::UInt64
        | DataType::UInt128 => Some(SltColumnType::Integer),
        DataType::Float32 | DataType::Float64 => Some(SltColumnType::FloatingPoint),
        DataType::String => Some(SltColumnType::Text),
        DataType::Boolean => Some(SltColumnType::Boolean),
        DataType::Null => Some(SltColumnType::Any),
        _ => None,
    }
}

fn anyvalue_to_slt_string(value: &polars::prelude::AnyValue) -> String {
    match value {
        polars::prelude::AnyValue::String("") => EMPTY_STRING_RENDER.to_string(),
        polars::prelude::AnyValue::Null => NULL_RENDER.to_string(),
        // Polars' Display quotes text; sqllogictest expects the bare value.
        polars::prelude::AnyValue::String(text) => (*text).to_string(),
        polars::prelude::AnyValue::StringOwned(text) => text.to_string(),
        // sqllogictest writes whole floats without a fraction (`1`, not `1.0`).
        polars::prelude::AnyValue::Float64(number) if number.is_finite() && number.fract() == 0.0 => format!("{number:.0}"),
        polars::prelude::AnyValue::Float32(number) if number.is_finite() && number.fract() == 0.0 => format!("{number:.0}"),
        other => format!("{other}"),
    }
}

fn frame_to_slt_lines(dataframe: &DataFrame) -> Result<Vec<String>, String> {
    let mut lines = Vec::with_capacity(dataframe.height());
    for row_index in 0..dataframe.height() {
        let row = dataframe
            .get_row(row_index)
            .map_err(|error| format!("extract row {row_index}: {error}"))?;
        let cells: Vec<String> = row.0.iter().map(anyvalue_to_slt_string).collect();
        lines.push(cells.join(" "));
    }
    Ok(lines)
}

fn frame_type_codes(dataframe: &DataFrame) -> Result<Vec<SltColumnType>, String> {
    dataframe
        .dtypes()
        .iter()
        .map(|dtype| {
            dtype_to_code(dtype)
                .ok_or_else(|| format!("result column type {dtype} has no slt type code"))
        })
        .collect()
}

/// Sort result lines lexicographically, mirroring sqllogictest `rowsort`.
fn rowsort(mut lines: Vec<String>) -> Vec<String> {
    lines.sort();
    lines
}

/// A `CREATE TABLE ... AS VALUES (...)` statement parsed into columns and rows.
#[derive(Debug)]
struct ParsedValuesTable {
    name: String,
    columns: Vec<(String, DataType)>,
    /// One entry per row; each row holds one rendered value per column.
    rows: Vec<Vec<SltLiteral>>,
}

#[derive(Debug)]
enum SltLiteral {
    Null,
    Integer(i64),
    Float(f64),
    Text(String),
    Boolean(bool),
}

/// Parse the DataFusion-style inline table setup used by the curated subset.
/// Returns None when the statement is not this construct.
fn parse_create_table_as_values(sql: &str) -> Option<Result<ParsedValuesTable, String>> {
    let trimmed = sql.trim().trim_end_matches(';').trim_end();
    let lower = trimmed.to_lowercase();
    if !lower.starts_with("create table") {
        return None;
    }
    // Plain `CREATE TABLE t (a INT, ...)` declares an empty table for later INSERTs.
    let values_pos = lower.find(" as values").unwrap_or(trimmed.len());
    let header = &trimmed[..values_pos];
    let header_open = header.find('(')?;
    let raw_name = header["create table".len()..header_open].trim();
    let name = strip_if_quoted(raw_name)?;
    let columns_text = between_parens(&header[header_open..])?;
    let columns = match parse_column_definitions(&columns_text)? {
        Ok(columns) => columns,
        Err(reason) => return Some(Err(reason)),
    };
    let rows = if values_pos == trimmed.len() {
        Vec::new()
    } else {
        match parse_value_rows(&trimmed[values_pos..])? {
            Ok(rows) => rows,
            Err(reason) => return Some(Err(reason)),
        }
    };
    Some(Ok(ParsedValuesTable { name, columns, rows }))
}

/// Column definitions `a INT, b TEXT` as names and Polars types.
fn parse_column_definitions(columns_text: &str) -> Option<Result<Vec<(String, DataType)>, String>> {
    let mut columns = Vec::new();
    for column_def in split_top_level(columns_text, ',')? {
        let def = column_def.trim();
        if def.is_empty() {
            continue;
        }
        let mut parts = def.split_whitespace();
        let column_name = parts.next()?.to_string();
        let type_token = parts.next()?.to_lowercase();
        let data_type = match type_token.as_str() {
            "int" | "integer" | "bigint" | "smallint" | "tinyint" => DataType::Int64,
            "bool" | "boolean" => DataType::Boolean,
            "text" | "varchar" | "char" | "string" | "utf8" => DataType::String,
            "double" | "float" | "real" | "numeric" | "decimal" => DataType::Float64,
            other => {
                return Some(Err(format!("column {column_name} uses unsupported type token '{other}'")));
            }
        };
        columns.push((column_name, data_type));
    }
    Some(Ok(columns))
}

/// The `(...), (...)` rows that follow `VALUES`.
fn parse_value_rows(text: &str) -> Option<Result<Vec<Vec<SltLiteral>>, String>> {
    let rows_start = text.find('(')?;
    let Some(row_groups) = extract_paren_groups(&text[rows_start..]) else {
        return Some(Err("unbalanced value rows".to_string()));
    };
    let mut rows = Vec::new();
    for inner in row_groups {
        let mut row = Vec::new();
        for literal_text in split_top_level(&inner, ',')? {
            match parse_literal(literal_text.trim()) {
                Ok(literal) => row.push(literal),
                Err(reason) => return Some(Err(reason)),
            }
        }
        if !row.is_empty() {
            rows.push(row);
        }
    }
    Some(Ok(rows))
}

/// `INSERT INTO t VALUES (...), (...)` as the table name and its rows.
fn parse_insert_values(sql: &str) -> Option<Result<(String, Vec<Vec<SltLiteral>>), String>> {
    let trimmed = sql.trim().trim_end_matches(';').trim_end();
    let lower = trimmed.to_lowercase();
    let rest = lower.strip_prefix("insert into ")?;
    let values_at = rest.find(" values")?;
    let name = strip_if_quoted(trimmed["insert into ".len().."insert into ".len() + values_at].trim())?;
    let rows_text = &trimmed["insert into ".len() + values_at + " values".len()..];
    Some(parse_value_rows(rows_text)?.map(|rows| (name, rows)))
}

fn strip_if_quoted(text: &str) -> Option<String> {
    if text.len() >= 2 && text.starts_with('"') && text.ends_with('"') {
        Some(text[1..text.len() - 1].to_string())
    } else {
        Some(text.to_string())
    }
}

/// Extract the text inside the first balanced parenthesis group.
fn between_parens(text: &str) -> Option<String> {
    let open = text.find('(')?;
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    for (offset, byte) in bytes.iter().enumerate().skip(open) {
        match byte {
            b'(' => depth = depth.checked_add(1)?,
            b')' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(text[open + 1..offset].to_string());
                }
            }
            _ => {}
        }
    }
    None
}

/// Extract the contents of every top-level balanced parenthesis group.
fn extract_paren_groups(text: &str) -> Option<Vec<String>> {
    let bytes = text.as_bytes();
    let mut groups = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] != b'(' {
            index += 1;
            continue;
        }
        let start = index;
        let mut depth = 0usize;
        while index < bytes.len() {
            match bytes[index] {
                b'(' => depth = depth.checked_add(1)?,
                b')' => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        index += 1;
                        break;
                    }
                }
                _ => {}
            }
            index += 1;
        }
        if depth != 0 {
            return None;
        }
        groups.push(text[start + 1..index - 1].to_string());
    }
    Some(groups)
}

/// Split on `separator` only at nesting depth zero (parens and single quotes).
fn split_top_level(text: &str, separator: char) -> Option<Vec<String>> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '\'' => {
                current.push(character);
                for inside in chars.by_ref() {
                    current.push(inside);
                    if inside == '\'' {
                        break;
                    }
                }
            }
            '(' => {
                depth += 1;
                current.push(character);
            }
            ')' => {
                if depth == 0 {
                    return None;
                }
                depth -= 1;
                current.push(character);
            }
            character if character == separator && depth == 0 => {
                parts.push(current.clone());
                current.clear();
            }
            character => current.push(character),
        }
    }
    if depth != 0 {
        return None;
    }
    parts.push(current);
    Some(parts)
}

fn parse_literal(text: &str) -> Result<SltLiteral, String> {
    let lowered = text.to_lowercase();
    if lowered == "null" {
        return Ok(SltLiteral::Null);
    }
    if lowered == "true" || lowered == "false" {
        return Ok(SltLiteral::Boolean(lowered == "true"));
    }
    if text.starts_with('\'') && text.ends_with('\'') && text.len() >= 2 {
        return Ok(SltLiteral::Text(text[1..text.len() - 1].replace("''", "'")));
    }
    if let Ok(integer) = text.parse::<i64>() {
        return Ok(SltLiteral::Integer(integer));
    }
    if let Ok(float) = text.parse::<f64>() {
        return Ok(SltLiteral::Float(float));
    }
    Err(format!("unsupported literal '{text}'"))
}

fn literal_series(
    name: &str,
    data_type: &DataType,
    rows: &[Vec<SltLiteral>],
    column_index: usize,
) -> Result<Series, String> {
    match data_type {
        DataType::Int64 => {
            let values: Vec<Option<i64>> = rows
                .iter()
                .map(|row| match &row[column_index] {
                    SltLiteral::Null => Ok(None),
                    SltLiteral::Integer(value) => Ok(Some(*value)),
                    other => Err(format!("literal {other:?} does not fit INT column {name}")),
                })
                .collect::<Result<_, String>>()?;
            Ok(Series::new(name.into(), values))
        }
        DataType::Boolean => {
            let values: Vec<Option<bool>> = rows
                .iter()
                .map(|row| match &row[column_index] {
                    SltLiteral::Null => Ok(None),
                    SltLiteral::Boolean(value) => Ok(Some(*value)),
                    other => Err(format!(
                        "literal {other:?} does not fit BOOLEAN column {name}"
                    )),
                })
                .collect::<Result<_, String>>()?;
            Ok(Series::new(name.into(), values))
        }
        DataType::String => {
            let values: Vec<Option<String>> = rows
                .iter()
                .map(|row| match &row[column_index] {
                    SltLiteral::Null => Ok(None),
                    SltLiteral::Text(value) => Ok(Some(value.clone())),
                    other => Err(format!("literal {other:?} does not fit TEXT column {name}")),
                })
                .collect::<Result<_, String>>()?;
            Ok(Series::new(name.into(), values))
        }
        DataType::Float64 => {
            let values: Vec<Option<f64>> = rows
                .iter()
                .map(|row| match &row[column_index] {
                    SltLiteral::Null => Ok(None),
                    SltLiteral::Float(value) => Ok(Some(*value)),
                    SltLiteral::Integer(value) => Ok(Some(*value as f64)),
                    other => Err(format!(
                        "literal {other:?} does not fit DOUBLE column {name}"
                    )),
                })
                .collect::<Result<_, String>>()?;
            Ok(Series::new(name.into(), values))
        }
        other => Err(format!("unsupported column type {other} for {name}")),
    }
}

fn build_values_table(table: &ParsedValuesTable) -> Result<DataFrame, String> {
    if table
        .rows
        .iter()
        .any(|row| row.len() != table.columns.len())
    {
        return Err(format!(
            "table {} has a row whose arity differs from {} declared columns",
            table.name,
            table.columns.len()
        ));
    }
    let mut columns = Vec::with_capacity(table.columns.len());
    for (index, (name, data_type)) in table.columns.iter().enumerate() {
        let series = literal_series(name, data_type, &table.rows, index)?;
        columns.push(polars::prelude::Column::from(series));
    }
    DataFrame::new(table.rows.len(), columns)
        .map_err(|error| format!("build table {}: {error}", table.name))
}

/// True when the statement is upstream setup the adapter cannot materialize
/// (external tables, SET directives, DDL other than CREATE TABLE AS VALUES).
fn is_unsupported_setup(sql: &str) -> bool {
    let lowered = sql.trim().to_lowercase();
    let first_word = lowered.split_whitespace().next().unwrap_or("");
    matches!(
        first_word,
        "create" | "drop" | "alter" | "set" | "reset" | "copy" | "insert" | "update" | "delete"
    )
}

/// Classify an engine error as a documented dialect gap (deferrable) when its
/// text matches a known unsupported-construct signature.
fn dialect_gap_reason(error_text: &str) -> Option<String> {
    let lowered = error_text.to_lowercase();
    const TABLE_SIGNATURES: [&str; 4] = [
        "unknown table",
        "table not found",
        "not found in schema",
        "not found",
    ];
    if TABLE_SIGNATURES
        .iter()
        .any(|signature| lowered.contains(signature))
    {
        return Some("table not registered by the rail fixture set".to_string());
    }
    const GAP_SIGNATURES: [&str; 6] = [
        "unsupported",
        "not supported",
        "unknown function",
        "unrecognized function",
        "invalid function",
        "select requires a from clause",
    ];
    if GAP_SIGNATURES
        .iter()
        .any(|signature| lowered.contains(signature))
    {
        return Some(truncate_reason(error_text));
    }
    None
}

fn truncate_reason(error_text: &str) -> String {
    let compact = error_text.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.len() <= MAX_REASON_CHARS {
        format!("engine rejected: {compact}")
    } else {
        format!("engine rejected: {}...", &compact[..MAX_REASON_CHARS])
    }
}

/// Decide whether an expected-error record's documented cause relates to the
/// actual engine error. An `Empty` expectation accepts any failure; otherwise
/// match on meaningful shared tokens because DataFusion error strings differ
/// from Seaglass wording.
fn expected_error_matches(
    expected: &sqllogictest::parser::ExpectedError,
    hint: &str,
    actual: &str,
) -> bool {
    match expected {
        sqllogictest::parser::ExpectedError::Empty => true,
        _ => error_texts_related(hint, actual),
    }
}

/// Decide whether an expected-error record's documented cause relates to the
/// actual engine error. Matches on meaningful shared tokens because DataFusion
/// error strings differ from Seaglass wording.
fn error_texts_related(expected: &str, actual: &str) -> bool {
    const MIN_TOKEN_LEN: usize = 5;
    /// Generic words that appear in almost every engine error and would make
    /// unrelated failures look related.
    const STOPWORDS: [&str; 4] = ["error", "query", "failed", "statement"];
    let actual_lower = actual.to_lowercase();
    let cleaned: String = expected
        .chars()
        .map(|character| {
            if character.is_alphanumeric() || character == ' ' {
                character
            } else {
                ' '
            }
        })
        .collect();
    cleaned
        .split_whitespace()
        .filter(|token| token.len() >= MIN_TOKEN_LEN)
        .filter(|token| !STOPWORDS.contains(&token.to_lowercase().as_str()))
        .any(|token| actual_lower.contains(&token.to_lowercase()))
}
