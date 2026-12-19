//! Migration adapters for integrating seaglass-sql with existing Seaglass code
//!
//! # FCIS: Functional Core
//!
//! All adapters are pure transformations — converting between expression types
//! and Polars expressions with no I/O or side effects.
//!
//! This module provides adapters to bridge the new expression system with the existing
//! transformation and validation infrastructure, allowing gradual migration while
//! maintaining backward compatibility.

mod expr;
mod filter;
mod ops;
mod rules;

pub mod expression_adapter {
    pub use super::expr::*;
}

pub mod transformation_adapter {
    pub use super::ops::*;
}

pub mod validation_adapter {
    pub use super::rules::*;
}

pub mod where_clause_adapter {
    pub use super::filter::*;
}

pub use expr::ExpressionAdapter;
pub use filter::{WhereClauseAdapter, scoped_condition};
pub use ops::{ExpressionTransformation, TransformationAdapter};
pub use rules::{ValidationAdapter, ValidationContext};

/// Common value type for adapters
#[derive(Debug, Clone, PartialEq)]
pub enum AdapterValue {
    Null,
    Boolean(bool),
    Integer(i64),
    Unsigned(u64),
    Unsigned128(u128),
    Float(f64),
    String(String),
    Date(String),
    DateTime(String),
    Time(String),
    Struct(Vec<AdapterValue>),
    List(Vec<AdapterValue>),
}

/// Resolve a leading minus before choosing integer versus float representation.
/// Parentheses and unary plus consume the caller's remaining evaluation depth.
pub(crate) fn negated_integer_literal(
    expr: &sqlparser::ast::Expr,
    mut remaining_depth: u32,
) -> Option<i64> {
    let mut operand = expr;
    loop {
        match operand {
            sqlparser::ast::Expr::Nested(inner)
            | sqlparser::ast::Expr::UnaryOp { op: sqlparser::ast::UnaryOperator::Plus, expr: inner } => {
                remaining_depth = remaining_depth.checked_sub(1)?;
                operand = inner;
            }
            sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) => {
                return i64::try_from(text.parse::<i128>().ok()?.checked_neg()?).ok();
            }
            _ => return None,
        }
    }
}

/// Parse native signed literal forms after the caller validates expression depth.
pub(crate) fn literal_signed_i64(expr: &sqlparser::ast::Expr) -> Option<i64> {
    match expr {
        sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) => {
            text.parse::<i64>().ok()
        }
        sqlparser::ast::Expr::UnaryOp {
            op: sqlparser::ast::UnaryOperator::Minus,
            expr,
        } => crate::adapters::negated_integer_literal(expr, u32::MAX),
        sqlparser::ast::Expr::UnaryOp {
            op: sqlparser::ast::UnaryOperator::Plus,
            expr,
        } => literal_signed_i64(expr),
        _ => None,
    }
}

/// SQL ROUND/TRUNC precision is a direct integer literal in 0..=15.
pub(crate) fn eval_round_precision(expr: &sqlparser::ast::Expr) -> Option<u32> {
    let sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) = expr else {
        return None;
    };
    let precision = text.parse::<u32>().ok()?;
    (precision <= 15).then_some(precision)
}

/// Most places a negative ROUND/TRUNC precision may name: 10^18 still fits an i64.
pub(crate) const MAX_NEGATIVE_ROUND_PLACES: u32 = 18;

/// The `k` of a literal negative precision `-k` (`ROUND(x, -2)` rounds to hundreds),
/// for `k` from 1 through [`MAX_NEGATIVE_ROUND_PLACES`].
pub(crate) fn eval_negative_round_places(expr: &sqlparser::ast::Expr) -> Option<u32> {
    let sqlparser::ast::Expr::UnaryOp { op: sqlparser::ast::UnaryOperator::Minus, expr } = expr else {
        return None;
    };
    let places = eval_round_precision_text(expr)?;
    (1..=MAX_NEGATIVE_ROUND_PLACES).contains(&places).then_some(places)
}

fn eval_round_precision_text(expr: &sqlparser::ast::Expr) -> Option<u32> {
    let sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) = expr else {
        return None;
    };
    text.parse::<u32>().ok()
}

/// Round (or truncate) an integer to a multiple of `10^places`, half away from zero.
/// `None` when the result does not fit an i64.
pub(crate) fn round_integer_to_tens(value: i64, places: u32, truncate: bool) -> Option<i64> {
    let unit = 10_i64.checked_pow(places)?;
    let (quotient, remainder) = (value / unit, value % unit);
    let adjust = if truncate || remainder.unsigned_abs() * 2 < unit.unsigned_abs() { 0 } else { value.signum() };
    quotient.checked_add(adjust)?.checked_mul(unit)
}

/// Round (or truncate) a float to a multiple of `10^places`, half away from zero.
pub(crate) fn round_float_to_tens(value: f64, places: u32, truncate: bool) -> f64 {
    let unit = 10_f64.powi(i32::try_from(places).unwrap_or(i32::MAX));
    let scaled = value / unit;
    if !scaled.is_finite() {
        return value;
    }
    (if truncate { scaled.trunc() } else { scaled.round() }) * unit
}

/// Convert a sqlparser value to AdapterValue
pub fn sqlparser_value_to_adapter(
    val: &sqlparser::ast::Value,
) -> crate::error::Result<AdapterValue> {
    match val {
        sqlparser::ast::Value::Null => Ok(AdapterValue::Null),
        sqlparser::ast::Value::Boolean(b) => Ok(AdapterValue::Boolean(*b)),
        sqlparser::ast::Value::Number(n, _) => {
            match n.parse::<i64>() {
                Ok(value) => Ok(AdapterValue::Integer(value)),
                Err(error) => {
                    // Only positive integer overflow can require UInt64; ordinary
                    // floating literals retain their existing direct fallback.
                    if matches!(error.kind(), std::num::IntErrorKind::PosOverflow) {
                        if let Ok(value) = n.parse::<u64>() {
                            return Ok(AdapterValue::Unsigned(value));
                        }
                    }
                    n.parse::<f64>().map(AdapterValue::Float).map_err(|_| {
                        crate::error::ExpressionError::SyntaxError(format!("Invalid number format: {n}"))
                    })
                }
            }
        }
        sqlparser::ast::Value::SingleQuotedString(s) => Ok(AdapterValue::String(s.clone())),
        sqlparser::ast::Value::DoubleQuotedString(s) => Ok(AdapterValue::String(s.clone())),
        _ => Err(crate::error::ExpressionError::UnsupportedType(format!(
            "Value type not supported: {val:?}"
        ))),
    }
}

/// The `YYYY-MM-DD` part of a complete ISO timestamp (`2024-02-29 13:45:00`,
/// `2024-02-29T13:45:00.123`), or `None` for any other text.
pub(crate) fn iso_timestamp_date(text: &str) -> Option<&str> {
    if text.len() <= 10 || !matches!(text.as_bytes()[10], b' ' | b'T') {
        return None;
    }
    ["%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%d %H:%M", "%Y-%m-%dT%H:%M"]
        .iter()
        .any(|layout| chrono::NaiveDateTime::parse_from_str(text, layout).is_ok())
        .then(|| &text[..10])
}

/// PostgreSQL / DuckDB replacement syntax as the regex crate's: `\\N` is capture group N,
/// `\\&` the whole match, and `\\\\` a backslash. `${N}` keeps working; text without a
/// recognized backslash escape is borrowed unchanged.
pub(crate) fn postgres_replacement(replacement: &str) -> std::borrow::Cow<'_, str> {
    let Some(first_backslash) = replacement.find('\\') else {
        return std::borrow::Cow::Borrowed(replacement);
    };
    if !replacement.as_bytes()[first_backslash..].windows(2).any(|pair| pair[0] == b'\\' && matches!(pair[1], b'0'..=b'9' | b'&' | b'\\')) {
        return std::borrow::Cow::Borrowed(replacement);
    }
    let mut out = String::with_capacity(replacement.len() + 4);
    out.push_str(&replacement[..first_backslash]);
    let mut chars = replacement[first_backslash..].chars().peekable();
    while let Some(character) = chars.next() {
        if character != '\\' {
            out.push(character);
            continue;
        }
        match chars.peek().copied() {
            Some(digit) if digit.is_ascii_digit() => {
                chars.next();
                out.push_str("${");
                out.push(digit);
                out.push('}');
            }
            Some('&') => {
                chars.next();
                out.push_str("${0}");
            }
            Some('\\') => {
                chars.next();
                out.push('\\');
            }
            _ => out.push('\\'),
        }
    }
    std::borrow::Cow::Owned(out)
}

/// Standard Soundex code: first ASCII letter plus three consonant digits.
pub(crate) fn soundex(text: &str) -> Option<String> {
    let mut letters = text.chars().filter(|c| c.is_alphabetic());
    let first = letters.next()?.to_ascii_uppercase();
    if !first.is_ascii_alphabetic() {
        return None;
    }
    let mut code = String::with_capacity(4);
    code.push(first);
    let mut previous = soundex_digit(first);
    for letter in letters {
        let upper = letter.to_ascii_uppercase();
        let Some(digit) = soundex_digit(upper) else {
            if matches!(upper, 'A' | 'E' | 'I' | 'O' | 'U' | 'Y') {
                previous = None;
            }
            continue;
        };
        if previous != Some(digit) {
            code.push(digit);
            if code.len() == 4 {
                break;
            }
        }
        previous = Some(digit);
    }
    while code.len() < 4 {
        code.push('0');
    }
    Some(code)
}

fn soundex_digit(letter: char) -> Option<char> {
    match letter {
        'B' | 'F' | 'P' | 'V' => Some('1'),
        'C' | 'G' | 'J' | 'K' | 'Q' | 'S' | 'X' | 'Z' => Some('2'),
        'D' | 'T' => Some('3'),
        'L' => Some('4'),
        'M' | 'N' => Some('5'),
        'R' => Some('6'),
        _ => None,
    }
}

/// Pure: TO_BASE64 / FROM_BASE64 / URL_ENCODE / URL_DECODE over UTF-8 text. The error
/// says why decoding failed.
pub(crate) fn text_codec(function: &str, value: &str) -> std::result::Result<String, &'static str> {
    match function {
        "TO_BASE64" | "BASE64" => Ok(base64_encode_bytes(value.as_bytes())),
        "NFC_NORMALIZE" => {
            use unicode_normalization::UnicodeNormalization as _;
            if value.is_ascii() { return Ok(value.to_owned()); }
            Ok(value.nfc().collect())
        }
        // Decompose, then drop combining marks: `é` becomes `e`.
        "STRIP_ACCENTS" => {
            use unicode_normalization::UnicodeNormalization as _;
            if value.is_ascii() { return Ok(value.to_owned()); }
            Ok(value.nfd().filter(|character| !unicode_normalization::char::is_combining_mark(*character)).collect())
        }
        "FROM_BASE64" => {
            let bytes = base64_decode_bytes(value)?;
            String::from_utf8(bytes).map_err(|_| "the bytes are not UTF-8 text")
        }
        "URL_ENCODE" => Ok(percent_encoding::utf8_percent_encode(value, percent_encoding::NON_ALPHANUMERIC).to_string()),
        _ => percent_encoding::percent_decode_str(value)
            .decode_utf8()
            .map(std::borrow::Cow::into_owned)
            .map_err(|_| "the bytes are not UTF-8 text"),
    }
}

/// Decode binary digits into bytes, padding the first partial byte with leading zeroes.
pub(crate) fn from_binary_digits(text: &str) -> std::result::Result<Vec<u8>, &'static str> {
    let mut output = Vec::with_capacity(text.len().div_ceil(8));
    for bits in text.as_bytes().rchunks(8).rev() {
        let mut value = 0_u8;
        for bit in bits {
            value = (value << 1) | match bit {
                b'0' => 0,
                b'1' => 1,
                _ => return Err("not a binary digit"),
            };
        }
        output.push(value);
    }
    Ok(output)
}

pub(crate) fn base64_encode_bytes(bytes: &[u8]) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

pub(crate) fn base64_decode_bytes(text: &str) -> std::result::Result<Vec<u8>, &'static str> {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.decode(text).map_err(|_| "not base64")
}

pub(crate) fn hex_digest(text: &str, sha256: bool) -> String {
    hex_digest_bytes(text.as_bytes(), sha256)
}

pub(crate) fn md5_number(text: &str) -> u128 {
    md5_number_bytes(text.as_bytes())
}

pub(crate) fn md5_number_bytes(bytes: &[u8]) -> u128 {
    use md5::Digest as _;
    u128::from_le_bytes(md5::Md5::digest(bytes).into())
}

pub(crate) fn hex_digest_bytes(bytes: &[u8], sha256: bool) -> String {
    use sha2::Digest as _;
    if sha256 {
        hex_encode_bytes(&sha2::Sha256::digest(bytes))
    } else {
        hex_encode_bytes(&md5::Md5::digest(bytes))
    }
}

pub(crate) fn hex_encode_bytes(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        hex.push(char::from(HEX[usize::from(byte >> 4)]));
        hex.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    hex
}

/// Split a path on both `/` and `\`, collapsing repeated separators, dropping a
/// trailing separator, and keeping a leading separator as its own root component.
pub(crate) fn path_split_components(path: &str) -> Vec<&str> {
    let mut components = Vec::new();
    let mut rest = path;
    if let Some(first) = path.chars().next() {
        if first == '/' || first == '\\' {
            components.push(if first == '/' { "/" } else { "\\" });
            rest = &path[first.len_utf8()..];
        }
    }
    components.extend(rest.split(['/', '\\']).filter(|component| !component.is_empty()));
    components
}

/// Parse numeric text as an integer the way DuckDB's text cast does: exact decimal
/// rounding (half away from zero), including scientific notation. Invalid text is None.
pub(crate) fn parse_integer_text(text: &str) -> Option<i128> {
    let trimmed = text.trim();
    let (negative, rest) = match trimmed.as_bytes().first() {
        Some(b'-') => (true, &trimmed[1..]),
        Some(b'+') => (false, &trimmed[1..]),
        _ => (false, trimmed),
    };
    let (mantissa_text, exponent) = match rest.find(['e', 'E']) {
        Some(index) => {
            let exponent: i32 = rest[index + 1..].parse().ok()?;
            (&rest[..index], exponent)
        }
        None => (rest, 0),
    };
    let (integer, fraction) = match mantissa_text.split_once('.') {
        Some((integer, fraction)) => (integer, fraction),
        None => (mantissa_text, ""),
    };
    if integer.is_empty() && fraction.is_empty() {
        return None;
    }
    if !integer.bytes().all(|byte| byte.is_ascii_digit()) || !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let fraction = fraction.trim_end_matches('0');
    let mut bytes = integer.bytes().chain(fraction.bytes());
    if bytes.clone().all(|byte| byte == b'0') {
        return Some(0);
    }
    let scale = i64::try_from(fraction.len()).ok()?.checked_sub(i64::from(exponent))?;
    let digit_count = integer.len().checked_add(fraction.len())?;
    let whole_digits = if scale > 0 {
        let fractional_digits = usize::try_from(scale).ok()?;
        if fractional_digits > digit_count {
            return Some(0);
        }
        digit_count - fractional_digits
    } else {
        digit_count
    };
    let mut rounded = 0_i128;
    for byte in bytes.by_ref().take(whole_digits) {
        rounded = rounded.checked_mul(10)?.checked_add(i128::from(byte - b'0'))?;
    }
    if scale > 0 {
        // Half away from zero depends only on the first discarded decimal digit.
        if bytes.next().is_some_and(|byte| byte >= b'5') {
            rounded = rounded.checked_add(1)?;
        }
    } else {
        let factor = 10_i128.checked_pow(u32::try_from(-scale).ok()?)?;
        rounded = rounded.checked_mul(factor)?;
    }
    Some(if negative { -rounded } else { rounded })
}

/// Strip a trailing `Z` or `+HH[:MM]` from ISO timestamp text. DuckDB's
/// `CAST(... AS TIMESTAMP)` keeps the written wall time and ignores the offset.
pub(crate) fn normalize_timestamp_timezone(text: &str) -> String {
    let trimmed = text.trim();
    if let Some(without_z) = trimmed.strip_suffix(['Z', 'z']) {
        return without_z.trim_end().to_string();
    }
    let time_start = trimmed
        .find(['T', ' '])
        .map(|index| index + 1)
        .or_else(|| trimmed.find(':'))
        .unwrap_or(trimmed.len());
    let bytes = trimmed.as_bytes();
    for index in (time_start..bytes.len()).rev() {
        let sign = matches!(bytes[index], b'+' | b'-');
        if !sign {
            continue;
        }
        let candidate = &trimmed[index..];
        let valid = match candidate.len() {
            3 => candidate[1..].bytes().all(|byte| byte.is_ascii_digit()),
            6 => {
                candidate.as_bytes()[3] == b':'
                    && candidate[1..3].bytes().all(|byte| byte.is_ascii_digit())
                    && candidate[4..].bytes().all(|byte| byte.is_ascii_digit())
            }
            _ => false,
        };
        if valid {
            return trimmed[..index].trim_end().to_string();
        }
        break;
    }
    trimmed.to_string()
}

/// The time-of-day part of timestamp-like text, for `CAST(... AS TIME)`: strips a
/// time-zone suffix, takes the part after `T`/space, and maps a bare date to midnight.
pub(crate) fn timestamp_time_text(text: &str) -> String {
    let mut normalized = normalize_timestamp_timezone(text);
    let trimmed = normalized.trim();
    if let Some((_, time)) = trimmed.split_once('T') {
        let start = normalized.len() - time.len();
        drop(normalized.drain(..start));
        return normalized;
    }
    if let Some((_, time)) = trimmed.split_once(' ') {
        if !time.is_empty() {
            let start = normalized.len() - time.len();
            drop(normalized.drain(..start));
            return normalized;
        }
    }
    if trimmed.contains(':') {
        return normalized;
    }
    if chrono::NaiveDate::parse_from_str(trimmed, "%Y-%m-%d").is_ok() {
        normalized.clear();
        normalized.push_str("00:00:00");
        return normalized;
    }
    normalized
}

/// The separator DuckDB's path helpers use: `/` when the path has one, else `\`.
fn path_separator(path: &str) -> char {
    if path.contains('/') { '/' } else { '\\' }
}

/// `PARSE_DIRNAME`: the first path component, `"/"` for a leading separator, or
/// an empty string when the path has no directory component.
pub(crate) fn parse_dirname(path: &str) -> String {
    let separator = path_separator(path);
    match path.split_once(separator) {
        None => String::new(),
        Some(("", _)) => separator.to_string(),
        Some((first, _)) => first.to_string(),
    }
}

/// `PARSE_DIRPATH`: every component except the last, joined by the separator.
pub(crate) fn parse_dirpath(path: &str) -> String {
    let separator = path_separator(path);
    path.rsplit_once(separator).map_or_else(String::new, |(directory, _)| directory.to_string())
}

/// The final path component, or `Some("")` when the path ends with a separator.
pub(crate) fn path_last_component(path: &str) -> Option<&str> {
    if path.is_empty() {
        return Some("");
    }
    Some(path.rsplit(['/', '\\']).next().unwrap_or(""))
}

/// Lowercase SHA-1 hex digest of `text`'s UTF-8 bytes.
pub(crate) fn hex_sha1(text: &str) -> String {
    hex_sha1_bytes(text.as_bytes())
}

pub(crate) fn hex_sha1_bytes(bytes: &[u8]) -> String {
    use sha1::Digest as _;
    hex_encode_bytes(&sha1::Sha1::digest(bytes))
}

/// Pure: `n!` for 0 through 20, the range that fits Int64.
pub(crate) fn factorial(value: i64) -> std::result::Result<i64, String> {
    u32::try_from(value)
        .ok()
        .filter(|value| *value <= 20)
        .map(|value| (1..=i64::from(value)).product::<i64>())
        .ok_or_else(|| format!("FACTORIAL({value}) needs 0 through 20"))
}

/// Pure: PostgreSQL's WIDTH_BUCKET, bucket 1..count over [low, high), 0 below, count + 1
/// at or above high; reversed bounds count downwards.
pub(crate) fn width_bucket(x: f64, low: f64, high: f64, count: i64) -> std::result::Result<i64, &'static str> {
    if count <= 0 || low == high || !low.is_finite() || !high.is_finite() {
        return Err("WIDTH_BUCKET needs a positive count and distinct finite bounds");
    }
    if x.is_nan() {
        return Err("WIDTH_BUCKET operand must not be NaN");
    }
    let (low, high, x) = if low < high { (low, high, x) } else { (-low, -high, -x) };
    Ok(if x < low {
        0
    } else if x >= high {
        return count.checked_add(1).ok_or("WIDTH_BUCKET result exceeds the BIGINT range");
    } else {
        let span = high - low;
        let fraction = if span.is_infinite() {
            (x * 0.5 - low * 0.5) / (high * 0.5 - low * 0.5)
        } else {
            (x - low) / span
        };
        let offset = if count <= (1_i64 << 53) {
            // Preserve ordinary floating-point bucket-boundary rounding.
            (fraction * count as f64) as u128
        } else {
            // Avoid rounding a large count to f64. The 53-bit significand times
            // a positive i64 fits in u128.
            let bits = fraction.to_bits();
            let exponent = ((bits >> 52) & 0x7ff) as u32;
            let mantissa = bits & ((1_u64 << 52) - 1);
            let (significand, shift) = if exponent == 0 {
                (mantissa, 1074)
            } else {
                (mantissa | (1_u64 << 52), 1075 - exponent)
            };
            let product = u128::from(significand) * count as u128;
            product.checked_shr(shift).unwrap_or(0)
        };
        (offset + 1).min(count as u128) as i64
    })
}

/// Pure: an integer's two's-complement digits in upper-case hex or binary (DuckDB).
pub(crate) fn integer_digits(number: i64, binary: bool) -> String {
    let bits = u64::from_ne_bytes(number.to_ne_bytes());
    if binary { format!("{bits:b}") } else { format!("{bits:X}") }
}

/// Pure: text's UTF-8 bytes as upper-case hex pairs or 8-bit binary groups (DuckDB).
pub(crate) fn byte_digits(text: &str, binary: bool) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    const BINARY: [&str; 16] = [
        "0000", "0001", "0010", "0011", "0100", "0101", "0110", "0111",
        "1000", "1001", "1010", "1011", "1100", "1101", "1110", "1111",
    ];
    let mut digits = String::with_capacity(text.len() * if binary { 8 } else { 2 });
    for byte in text.bytes() {
        if binary {
            digits.push_str(BINARY[usize::from(byte >> 4)]);
            digits.push_str(BINARY[usize::from(byte & 0x0f)]);
        } else {
            digits.push(char::from(HEX[usize::from(byte >> 4)]));
            digits.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
    }
    digits
}

/// Pure: hex digit pairs back to UTF-8 text; an odd count reads a leading zero.
pub(crate) fn unhex(text: &str) -> std::result::Result<Vec<u8>, &'static str> {
    let nibble = |digit: u8| match digit {
        b'0'..=b'9' => Ok(digit - b'0'),
        b'a'..=b'f' => Ok(digit - b'a' + 10),
        b'A'..=b'F' => Ok(digit - b'A' + 10),
        _ => Err("not a hex digit"),
    };
    let mut output = Vec::with_capacity(text.len().div_ceil(2));
    let mut digits = text.bytes();
    if text.len() % 2 == 1 {
        if let Some(digit) = digits.next() {
            output.push(nibble(digit)?);
        }
    }
    while let Some(high) = digits.next() {
        let low = digits.next().ok_or("not a hex digit")?;
        output.push(nibble(high)? * 16 + nibble(low)?);
    }
    Ok(output)
}

/// Pure: Jaro or Jaro-Winkler similarity in [0, 1]; two empty strings score 0, as DuckDB.
pub(crate) fn jaro_similarity(left: &str, right: &str, winkler: bool) -> f64 {
    if left.is_empty() && right.is_empty() {
        0.0
    } else if winkler {
        strsim::jaro_winkler(left, right)
    } else {
        strsim::jaro(left, right)
    }
}

/// Pure: DuckDB's FORMAT_BYTES, `N bytes` below 1 KiB, otherwise binary units with one
/// truncated decimal (`1500` is `1.4 KiB`).
pub(crate) fn format_bytes(bytes: i64) -> String {
    let sign = if bytes < 0 { "-" } else { "" };
    let magnitude = bytes.unsigned_abs();
    if magnitude < 1024 {
        return format!("{bytes} bytes");
    }
    let units = ["KiB", "MiB", "GiB", "TiB", "PiB"];
    let mut unit = 1024_u64;
    let mut index = 0;
    while index + 1 < units.len() && magnitude / unit >= 1024 {
        unit *= 1024;
        index += 1;
    }
    let whole = magnitude / unit;
    // The largest unit is 2^50; its remainder times ten fits in u64.
    let tenths = (magnitude % unit) * 10 / unit;
    format!("{sign}{whole}.{tenths} {}", units[index])
}

/// Decimal-unit byte size (`1.5 kB`), DuckDB's `formatreadabledecimalsize`.
pub(crate) fn format_decimal_bytes(bytes: i64) -> String {
    let sign = if bytes < 0 { "-" } else { "" };
    let magnitude = bytes.unsigned_abs();
    if magnitude < 1000 {
        return format!("{bytes} bytes");
    }
    let units = ["kB", "MB", "GB", "TB", "PB"];
    let mut unit = 1000_u64;
    let mut index = 0;
    while index + 1 < units.len() && magnitude / unit >= 1000 {
        unit *= 1000;
        index += 1;
    }
    let whole = magnitude / unit;
    // The largest unit is 10^15; its remainder times ten fits in u64.
    let tenths = (magnitude % unit) * 10 / unit;
    format!("{sign}{whole}.{tenths} {}", units[index])
}

/// Parse DuckDB's `parse_formatted_bytes` syntax: a number, optional space, and a
/// KB/MB/GB/TB (1000^i) or KiB/MiB/GiB/TiB (1024^i) unit. Fractions truncate.
pub(crate) fn parse_formatted_bytes(text: &str) -> std::result::Result<i64, String> {
    let trimmed = text.trim_start();
    let number_end = {
        let bytes = trimmed.as_bytes();
        let mut index = 0;
        if matches!(bytes.first(), Some(b'+' | b'-')) {
            index += 1;
        }
        let mut seen_digit = false;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            seen_digit = true;
            index += 1;
        }
        if index < bytes.len() && bytes[index] == b'.' {
            index += 1;
            while index < bytes.len() && bytes[index].is_ascii_digit() {
                seen_digit = true;
                index += 1;
            }
        }
        if seen_digit && index < bytes.len() && matches!(bytes[index], b'e' | b'E') {
            let exponent_start = index;
            index += 1;
            if index < bytes.len() && matches!(bytes[index], b'+' | b'-') {
                index += 1;
            }
            let digits_start = index;
            while index < bytes.len() && bytes[index].is_ascii_digit() {
                index += 1;
            }
            if index == digits_start {
                index = exponent_start;
            }
        }
        if seen_digit { index } else { 0 }
    };
    if number_end == 0 {
        return Err("Memory must have a number (e.g. 1GB)".to_string());
    }
    let value: f64 = trimmed[..number_end]
        .parse()
        .map_err(|_| "Memory must have a number (e.g. 1GB)".to_string())?;
    if value < 0.0 {
        return Err("Memory cannot be negative".to_string());
    }
    let unit = trimmed[number_end..].trim_start();
    let unit_end = unit
        .find(|character: char| !character.is_ascii_alphabetic())
        .unwrap_or(unit.len());
    let written = &unit[..unit_end];
    if written.is_empty() {
        return Err("Unknown unit for memory: '' (expected: KB, MB, GB, TB for 1000^i units or KiB, MiB, GiB, TiB for 1024^i units)".to_string());
    }
    let lower = if written.bytes().any(|byte| byte.is_ascii_uppercase()) {
        std::borrow::Cow::Owned(written.to_ascii_lowercase())
    } else {
        std::borrow::Cow::Borrowed(written)
    };
    let (prefix, binary) = if lower == "b" {
        (None, false)
    } else {
        let body = lower.strip_suffix('b').unwrap_or(&lower);
        let binary = body.ends_with('i');
        if binary && !lower.ends_with('b') {
            return Err(format!(
                "Unknown unit for memory: '{lower}' (expected: KB, MB, GB, TB for 1000^i units or KiB, MiB, GiB, TiB for 1024^i units)"
            ));
        }
        let prefix = body.strip_suffix('i').unwrap_or(body);
        match prefix {
            "k" | "m" | "g" | "t" => (Some(prefix), binary),
            _ => {
                return Err(format!(
                    "Unknown unit for memory: '{lower}' (expected: KB, MB, GB, TB for 1000^i units or KiB, MiB, GiB, TiB for 1024^i units)"
                ))
            }
        }
    };
    let multiplier = if let Some(prefix) = prefix {
        let power = match prefix {
            "k" => 1,
            "m" => 2,
            "g" => 3,
            _ => 4,
        };
        if binary { 1024_u64.pow(power) } else { 1000_u64.pow(power) }
    } else {
        1
    };
    let bytes = value * multiplier as f64;
    if !bytes.is_finite() || bytes > i64::MAX as f64 {
        return Err(format!("Memory value is too large: {written}"));
    }
    Ok(bytes as i64)
}

/// Pure: SQL `<<` / `>>` on BIGINT. A left shift is a checked multiply by 2^amount (0 stays
/// 0 however far it moves); a right shift is arithmetic, rounding toward negative
/// infinity, so 64 or more bits leave 0 or -1. A negative amount is refused.
pub(crate) fn shift_integer(value: i64, amount: i64, left: bool) -> std::result::Result<i64, String> {
    let direction = if left { "left" } else { "right" };
    if amount < 0 {
        return Err(format!("cannot {direction}-shift by the negative amount {amount}"));
    }
    let shift = u32::try_from(amount).unwrap_or(u32::MAX);
    if !left {
        return Ok(value >> shift.min(63));
    }
    if value == 0 {
        return Ok(0);
    }
    1_i64
        .checked_shl(shift)
        .filter(|_| shift < 63)
        .and_then(|scale| value.checked_mul(scale))
        .or_else(|| (amount == 63 && value == -1).then_some(i64::MIN))
        .ok_or_else(|| format!("overflow in left shift ({value} << {amount}) outside the 64-bit integer range"))
}

/// Pure: ATAN2(y, x), FMOD(a, b) (DuckDB's: the remainder takes the divisor's sign, as
/// floor modulo, and zero is +0), and NEXTAFTER(a, b) (the next float after `a` toward `b`).
pub(crate) fn float_binary(name: &str, a: f64, b: f64) -> f64 {
    match name {
        "FMOD" => {
            // `a - b * floor(a / b)`, written as DuckDB computes it so the rounding matches.
            let remainder = a - b * (a / b).floor();
            if remainder == 0.0 { 0.0 } else { remainder }
        }
        "NEXTAFTER" => {
            if a.is_nan() || b.is_nan() {
                f64::NAN
            } else if a < b {
                a.next_up()
            } else if a > b {
                a.next_down()
            } else {
                b
            }
        }
        _ => a.atan2(b),
    }
}

/// Pure: DuckDB's EVEN, rounding away from zero to the next even integer.
pub(crate) fn round_to_even_away(value: f64) -> f64 {
    let magnitude = value.abs().ceil();
    let even = if magnitude % 2.0 == 1.0 { magnitude + 1.0 } else { magnitude };
    even.copysign(value)
}
