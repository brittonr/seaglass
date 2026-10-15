//! Adapters bridging seaglass-viewmodel to Dioxus framework types.
//!
//! Imperative shell: wraps dioxus-radio types to implement the
//! framework-agnostic `StateAccess` trait from seaglass-viewmodel.

pub mod state_access;

pub use state_access::RadioStateAccess;
