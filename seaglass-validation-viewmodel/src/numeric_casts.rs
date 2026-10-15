//! Checked numeric conversions for viewmodel code.
//!
//! Keeps fallback behavior explicit so display and command code do not hide
//! impossible platform-size failures behind sentinel values.

/// Convert a `usize` count or index into `u64`.
///
/// Seaglass supports pointer widths where `usize` always fits into `u64`.
const _: () = assert!(usize::BITS <= u64::BITS);

pub(crate) fn usize_to_u64(value: usize, _what: &str) -> u64 {
    value as u64
}

/// Convert a `u64` limit into `usize`, capping it at a natural upper bound.
///
/// Use this when the caller already has a concrete bound such as a slice length
/// or display limit.
pub(crate) fn bounded_u64_to_usize(value: u64, upper_bound: usize) -> usize {
    match usize::try_from(value) {
        Ok(value) => value.min(upper_bound),
        Err(_) => upper_bound,
    }
}
