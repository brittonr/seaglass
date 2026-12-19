//! Seaglass-specific typed Nickel evaluators.
//!
//! Generic Nickel evaluation is delegated to `seaglass-nickel-eval`; this
//! module supplies bundled stdlib import paths and Seaglass contracts.

use serde::de::DeserializeOwned;

include!("runtime/first.rs");
include!("runtime/second.rs");
include!("runtime/third.rs");
include!("runtime/fourth.rs");
include!("runtime/fifth.rs");
include!("runtime/seventh.rs");
include!("runtime/sixth.rs");
include!("runtime/eighth.rs");
