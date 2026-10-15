#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Test-only shell-boundary time capture helpers.
//!
//! Keeps ambient clock reads out of crates under Tiger Style cleanup while
//! still letting tests mint explicit merge instants at the shell edge.

#[cfg(not(target_arch = "wasm32"))]
pub type MergeInstant = std::time::Instant;
#[cfg(target_arch = "wasm32")]
pub type MergeInstant = web_time::Instant;

#[inline]
pub fn merge_instant() -> MergeInstant {
    MergeInstant::now()
}
