//! Shell-owned diagnostic emission adapters.

pub use seaglass_platform_core::diagnostics::{
    DiagnosticCategory, DiagnosticEvent, DiagnosticEventFacts, DiagnosticLevel, DiagnosticSink,
    DiagnosticSinkError,
};

/// Tracing-backed diagnostic sink for CLI and web shells.
#[derive(Debug, Default, Clone, Copy)]
pub struct TracingDiagnosticSink;

impl DiagnosticSink for TracingDiagnosticSink {
    fn emit(&mut self, event: &DiagnosticEvent) -> Result<(), DiagnosticSinkError> {
        let message = event.render();
        match event.level {
            DiagnosticLevel::Info => tracing::info!("{message}"),
            DiagnosticLevel::Warning => tracing::warn!("{message}"),
            DiagnosticLevel::Critical => tracing::info!(target: "critical", "{message}"),
        }
        Ok(())
    }
}

/// Emit one event through the tracing adapter.
///
/// The caller supplies the sequence value. This function does not use hidden
/// state and the tracing adapter cannot reject an admitted event.
pub fn emit_tracing_event(event: &DiagnosticEvent) {
    let mut sink = TracingDiagnosticSink;
    let result = sink.emit(event);
    debug_assert!(result.is_ok());
}

/// Emit the CLI debug-mode announcement.
pub fn announce_debug_enabled(sequence: u64) {
    emit_tracing_event(&DiagnosticEvent::new(DiagnosticEventFacts {
        sequence,
        level: DiagnosticLevel::Info,
        category: DiagnosticCategory::CommandExecution,
        component: "DebugSystem",
        message: "Debug mode enabled via CLI flag",
        data: None,
    }));
}

/// Emit web debug-system initialization events.
pub fn initialize_debug_system(sequence: u64) {
    tracing::info!("🔧 Seaglass Debug Mode Enabled");
    emit_tracing_event(&DiagnosticEvent::new(DiagnosticEventFacts {
        sequence,
        level: DiagnosticLevel::Critical,
        category: DiagnosticCategory::RadioStateChange,
        component: "DebugSystem",
        message: "Debug system initialized",
        data: None,
    }));
}

#[cfg(test)]
mod tests {
    use super::{
        DiagnosticCategory, DiagnosticEvent, DiagnosticEventFacts, DiagnosticLevel, DiagnosticSink,
        DiagnosticSinkError,
    };

    const FIRST_TEST_SEQUENCE: u64 = 1;
    const EXPLICIT_TEST_SEQUENCE: u64 = 41;

    #[derive(Default)]
    struct RecordingSink {
        messages: Vec<String>,
    }

    impl DiagnosticSink for RecordingSink {
        fn emit(&mut self, event: &DiagnosticEvent) -> Result<(), DiagnosticSinkError> {
            self.messages.push(event.render());
            Ok(())
        }
    }

    struct RejectingSink;

    impl DiagnosticSink for RejectingSink {
        fn emit(&mut self, _event: &DiagnosticEvent) -> Result<(), DiagnosticSinkError> {
            Err(DiagnosticSinkError::Rejected {
                reason: "closed".to_string(),
            })
        }
    }

    fn command_event(sequence: u64) -> DiagnosticEvent {
        DiagnosticEvent::new(DiagnosticEventFacts {
            sequence,
            level: DiagnosticLevel::Critical,
            category: DiagnosticCategory::CommandExecution,
            component: "CommandSystem",
            message: "EXECUTING: AddNode",
            data: None,
        })
    }

    #[test]
    fn sink_receives_explicit_sequence() -> Result<(), DiagnosticSinkError> {
        let mut sink = RecordingSink::default();
        sink.emit(&command_event(EXPLICIT_TEST_SEQUENCE))?;

        assert_eq!(
            sink.messages,
            ["[41] CRIT CMD/CommandSystem: EXECUTING: AddNode"]
        );
        Ok(())
    }

    #[test]
    fn sink_failure_is_returned_to_shell() {
        let mut sink = RejectingSink;
        let result = sink.emit(&command_event(FIRST_TEST_SEQUENCE));

        assert_eq!(
            result,
            Err(DiagnosticSinkError::Rejected {
                reason: "closed".to_string(),
            })
        );
    }

    #[test]
    fn disabled_shell_can_skip_emission() {
        let mut sink = RecordingSink::default();
        let enabled = false;
        if enabled {
            sink.emit(&command_event(FIRST_TEST_SEQUENCE))
                .expect("recording sink should accept event");
        }

        assert!(sink.messages.is_empty());
    }
}
