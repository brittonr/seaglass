//! Validate transformation parameters against registry metadata.
//!
//! Functional core: checks parameter presence and types without I/O. Uses
//! registry metadata to validate values in a parsed pipeline's JSON
//! representation before runtime transformation dispatch.

#[cfg(feature = "registry-contracts")]

include!("checking/first.rs");
include!("checking/second.rs");
include!("checking/third.rs");
include!("checking/fourth.rs");
include!("checking/fifth.rs");
