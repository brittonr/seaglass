//! Pipeline serialization format detection and conversion.
//!
//! This module is the single owner for pipeline format types, limits, codecs,
//! serialization, and deserialization. Bounded source parts keep that public
//! ownership intact while separating review concerns.

// r[impl tigerstyle.pipeline-io-burndown]
// r[impl tigerstyle.pipeline-io-burndown.modules]
// r[impl tigerstyle.pipeline-io-burndown.owner-paths]
// r[impl tigerstyle.pipeline-io-burndown.closed-mappings]
include!("interchange/model.rs");
include!("interchange/detection.rs");
include!("interchange/durable.rs");
include!("interchange/conversion.rs");
include!("interchange/guard.rs");
include!("interchange/text.rs");

#[cfg(test)]
mod tests;
