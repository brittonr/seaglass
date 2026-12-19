//! Borrowed CSV field boundaries for the line-based delimiter checks in
//! `formats::separators`.
//!
//! Quotes only open fields at field boundaries; doubled quotes stay inside a
//! quoted field. Dialect detection uses its own record parser
//! (`detection::dialect`), which also follows quoted newlines.

pub(crate) fn fields(record: &str, separator: u8, quote: Option<u8>) -> impl Iterator<Item = &str> {
    debug_assert!(separator.is_ascii(), "CSV separators must be ASCII");
    debug_assert!(
        quote.is_none_or(|byte| byte.is_ascii()),
        "CSV quotes must be ASCII"
    );
    let mut remaining = Some(record);
    std::iter::from_fn(move || {
        let field = remaining.take()?;
        let end = if quote.is_some_and(|quote| field.as_bytes().first() == Some(&quote)) {
            let mut in_quotes = false;
            field.bytes().position(|byte| {
                if Some(byte) == quote {
                    in_quotes = !in_quotes;
                }
                byte == separator && !in_quotes
            })
        } else {
            field.find(char::from(separator))
        };
        if let Some(end) = end {
            remaining = Some(&field[end + 1..]);
            Some(&field[..end])
        } else {
            Some(field)
        }
    })
}
