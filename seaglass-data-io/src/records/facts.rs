//! Pure JSON tabular byte-layout facts.

const UTF8_BOM_TEXT: &str = "\u{feff}";
const UTF8_BOM: &[u8] = UTF8_BOM_TEXT.as_bytes();
const JSON_ARRAY_START: u8 = b'[';
const JSON_OBJECT_START: u8 = b'{';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonTabularLayout {
    ArrayDocument,
    NewlineDelimitedObjects,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JsonFormatFacts {
    pub layout: JsonTabularLayout,
    pub has_utf8_bom: bool,
    pub leading_byte: Option<u8>,
}

/// Detect reusable JSON tabular format facts without backend materialization.
pub fn detect_json_format_facts(data: &[u8]) -> JsonFormatFacts {
    let (payload, has_utf8_bom) = strip_utf8_bom(data);
    let leading_byte = first_non_whitespace_byte(payload);
    JsonFormatFacts {
        layout: layout_for_leading_byte(leading_byte),
        has_utf8_bom,
        leading_byte,
    }
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "stable slice prefix matching is not const-compatible"
    )
)]
fn strip_utf8_bom(data: &[u8]) -> (&[u8], bool) {
    match data.strip_prefix(UTF8_BOM) {
        Some(payload) => (payload, true),
        None => (data, false),
    }
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "stable slice iteration predicates are not const-compatible"
    )
)]
fn first_non_whitespace_byte(data: &[u8]) -> Option<u8> {
    data.iter()
        .copied()
        .find(|byte| !byte.is_ascii_whitespace())
}

const fn layout_for_leading_byte(leading_byte: Option<u8>) -> JsonTabularLayout {
    match leading_byte {
        Some(JSON_OBJECT_START) => JsonTabularLayout::NewlineDelimitedObjects,
        Some(JSON_ARRAY_START) | Some(_) | None => JsonTabularLayout::ArrayDocument,
    }
}
