//! Rust-owned DTO contract registry and deterministic Nickel generation.
//!
//! The registry in this module is the Rust source-of-truth for agent-facing
//! DTO contract families that Nickel validates as generated artifacts. Runtime
//! behavior remains in the owning Rust crates; these contracts validate shape
//! and fixture compatibility at the JSON/Nickel boundary.

include!("derivation/first.rs");
include!("derivation/second.rs");
include!("derivation/third.rs");
include!("derivation/fourth.rs");
include!("derivation/fifth.rs");
include!("derivation/sixth.rs");
include!("derivation/seventh.rs");
include!("derivation/eighth.rs");
