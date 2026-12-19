// src/bin/cli/commands/mod.rs

pub mod compile;
pub mod connections;
pub mod contracts;
pub mod convert;
pub mod diff;
pub mod executor_managed;
pub mod generate;
pub mod list;
pub mod new;
pub mod processports;
pub mod schema;
pub mod share;
pub mod tui;
pub mod validate;

/// UTF-8 BOM bytes accepted at the start of a JSON document.
const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";

/// Strip one leading UTF-8 BOM before handing a JSON file to serde.
pub(crate) fn strip_utf8_bom(bytes: &[u8]) -> &[u8] {
    debug_assert!(isize::try_from(bytes.len()).is_ok());
    bytes.strip_prefix(UTF8_BOM).unwrap_or(bytes)
}
