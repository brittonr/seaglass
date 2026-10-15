//! Generate Nickel contracts from transformation and plugin metadata.
//!
//! Functional core: all functions are pure `Metadata → String` transforms.
//! No I/O, no registry access. Callers provide metadata.

include!("generation/first.rs");
include!("generation/second.rs");
include!("generation/third.rs");
include!("generation/fourth.rs");
include!("generation/fifth.rs");
include!("generation/sixth.rs");
