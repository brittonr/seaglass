//! Retry and flake evidence records for browser harness retries.
//!
//! Functional core: retry records, validation, aggregation, budget checks, and
//! report rendering are pure over in-memory values. Imperative shell helpers at
//! the bottom own JSONL reads and append-only writes.

include!("stability/part01.rs");
include!("stability/part02.rs");
include!("stability/part03.rs");
