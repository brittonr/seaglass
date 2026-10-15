//! Web-shell diagnostic helpers.

#[cfg(feature = "debug")]
use seaglass_platform::diagnostics::{
    emit_tracing_event, DiagnosticCategory, DiagnosticEvent, DiagnosticEventFacts, DiagnosticLevel,
};

#[cfg(feature = "debug")]
const DEFAULT_WEB_DIAGNOSTIC_SEQUENCE: u64 = 0;

/// Named facts for one component-render diagnostic.
#[derive(Debug, Clone, Copy)]
pub struct ComponentRender<'a> {
    pub component: &'a str,
    pub message: &'a str,
}

/// Emit one component-render event when the web debug feature is enabled.
pub fn component_render(request: ComponentRender<'_>) {
    #[cfg(feature = "debug")]
    emit_tracing_event(&DiagnosticEvent::new(DiagnosticEventFacts {
        sequence: DEFAULT_WEB_DIAGNOSTIC_SEQUENCE,
        level: DiagnosticLevel::Info,
        category: DiagnosticCategory::UiComponentRender,
        component: request.component,
        message: &format!("RENDER: {}", request.message),
        data: None,
    }));

    #[cfg(not(feature = "debug"))]
    let _ = request;
}

/// Named facts for one command-failure diagnostic.
#[derive(Debug, Clone, Copy)]
pub struct CommandFailure<'a> {
    pub component: &'a str,
    pub message: &'a str,
}

/// Emit one command failure event when the web debug feature is enabled.
pub fn command_failure(request: CommandFailure<'_>) {
    #[cfg(feature = "debug")]
    emit_tracing_event(&DiagnosticEvent::new(DiagnosticEventFacts {
        sequence: DEFAULT_WEB_DIAGNOSTIC_SEQUENCE,
        level: DiagnosticLevel::Critical,
        category: DiagnosticCategory::CommandExecution,
        component: request.component,
        message: request.message,
        data: None,
    }));

    #[cfg(not(feature = "debug"))]
    let _ = request;
}

/// Named facts for one transformation-action diagnostic.
#[derive(Debug, Clone, Copy)]
pub struct TransformationAction<'a> {
    pub node_id: &'a str,
    pub action: &'a str,
    pub transformation_count: u32,
    pub details: Option<&'a str>,
}

/// Emit one transformation action when the web debug feature is enabled.
pub fn transformation_action(request: TransformationAction<'_>) {
    debug_assert!(!request.node_id.is_empty());
    debug_assert!(!request.action.is_empty());
    let message = request.details.map_or_else(
        || {
            format!(
                "Node {}: {} (count: {})",
                request.node_id, request.action, request.transformation_count
            )
        },
        |detail| {
            format!(
                "Node {}: {} (count: {}) - {detail}",
                request.node_id, request.action, request.transformation_count
            )
        },
    );

    #[cfg(feature = "debug")]
    emit_tracing_event(&DiagnosticEvent::new(DiagnosticEventFacts {
        sequence: DEFAULT_WEB_DIAGNOSTIC_SEQUENCE,
        level: DiagnosticLevel::Warning,
        category: DiagnosticCategory::TransformationAction,
        component: "TransformationAction",
        message: &message,
        data: None,
    }));

    #[cfg(not(feature = "debug"))]
    let _ = message;
}

/// Emit one state observation when the web debug feature is enabled.
pub fn state_observation(component: &str, message: String) {
    #[cfg(feature = "debug")]
    emit_tracing_event(&DiagnosticEvent::new(DiagnosticEventFacts {
        sequence: DEFAULT_WEB_DIAGNOSTIC_SEQUENCE,
        level: DiagnosticLevel::Info,
        category: DiagnosticCategory::UiComponentRender,
        component,
        message: &message,
        data: None,
    }));

    #[cfg(not(feature = "debug"))]
    let _ = (component, message);
}

#[cfg(test)]
mod tests {
    #[test]
    fn disabled_helpers_do_not_require_a_sink() {
        super::component_render(super::ComponentRender {
            component: "Table",
            message: "start",
        });
        super::command_failure(super::CommandFailure {
            component: "Table",
            message: "failed",
        });
        super::state_observation("Table", "state".to_string());
        super::transformation_action(super::TransformationAction {
            node_id: "node",
            action: "start",
            transformation_count: 0,
            details: None,
        });
    }
}
