//! Compatibility exports for pure diagnostic event contracts.
//!
//! Sequencing and emission live in shell-owned diagnostics modules. New code
//! should import these contracts from `seaglass-platform-core` directly.

pub use seaglass_platform_core::diagnostics::{
    DiagnosticCategory as DebugEventType, DiagnosticEvent as DebugEvent,
    DiagnosticEventFacts as DebugEventFacts, DiagnosticLevel as DebugLevel, DiagnosticSink,
    DiagnosticSinkError,
};

/// Report whether the compatibility crate was built with debug support.
pub const fn is_debug_enabled() -> bool {
    cfg!(feature = "debug")
}

#[cfg(test)]
mod tests {
    use super::{DebugEvent, DebugEventFacts, DebugEventType, DebugLevel};

    const EXPLICIT_TEST_SEQUENCE: u64 = 5;

    #[test]
    fn compatibility_event_requires_explicit_sequence() {
        let event = DebugEvent::new(DebugEventFacts {
            sequence: EXPLICIT_TEST_SEQUENCE,
            level: DebugLevel::Info,
            category: DebugEventType::CacheOperation,
            component: "Cache",
            message: "hit",
            data: None,
        });

        assert_eq!(event.sequence, EXPLICIT_TEST_SEQUENCE);
        assert_eq!(event.render(), "[5] INFO CACHE/Cache: hit");
    }
}
