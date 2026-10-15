//! Pure diagnostic event contracts shared by application shells.

use thiserror::Error;

/// Severity assigned to one diagnostic event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticLevel {
    Info,
    Warning,
    Critical,
}

impl DiagnosticLevel {
    /// Stable display label for diagnostic output.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new diagnostic levels require an explicit stable protocol label"
        )
    )]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Warning => "WARN",
            Self::Critical => "CRIT",
        }
    }
}

/// Category assigned to one diagnostic event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticCategory {
    RadioStateChange,
    CommandExecution,
    UiComponentRender,
    TransformationAction,
    NodeSelection,
    FileOperation,
    CacheOperation,
}

impl DiagnosticCategory {
    /// Stable display label for diagnostic output.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new diagnostic categories require an explicit stable protocol label"
        )
    )]
    pub const fn label(self) -> &'static str {
        match self {
            Self::RadioStateChange => "RADIO",
            Self::CommandExecution => "CMD",
            Self::UiComponentRender => "UI",
            Self::TransformationAction => "TRANS",
            Self::NodeSelection => "NODE",
            Self::FileOperation => "FILE",
            Self::CacheOperation => "CACHE",
        }
    }
}

/// Constructor facts for one diagnostic event.
#[derive(Debug)]
pub struct DiagnosticEventFacts<'a> {
    pub sequence: u64,
    pub level: DiagnosticLevel,
    pub category: DiagnosticCategory,
    pub component: &'a str,
    pub message: &'a str,
    pub data: Option<String>,
}

/// Explicit, effect-free facts for one diagnostic event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticEvent {
    pub sequence: u64,
    pub level: DiagnosticLevel,
    pub category: DiagnosticCategory,
    pub component: String,
    pub message: String,
    pub data: Option<String>,
}

impl DiagnosticEvent {
    /// Build an event with caller-owned facts and sequence value.
    pub fn new(facts: DiagnosticEventFacts<'_>) -> Self {
        Self {
            sequence: facts.sequence,
            level: facts.level,
            category: facts.category,
            component: facts.component.to_string(),
            message: facts.message.to_string(),
            data: facts.data,
        }
    }

    /// Render the stable message consumed by shell adapters.
    pub fn render(&self) -> String {
        let prefix = format!(
            "[{}] {} {}/{}: {}",
            self.sequence,
            self.level.label(),
            self.category.label(),
            self.component,
            self.message
        );
        match &self.data {
            Some(data) => format!("{prefix} | Data: {data}"),
            None => prefix,
        }
    }
}

/// Structured failure returned by a diagnostic sink.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DiagnosticSinkError {
    #[error("diagnostic sink rejected event: {reason}")]
    Rejected { reason: String },
}

/// Application-owned capability for diagnostic emission.
pub trait DiagnosticSink {
    fn emit(&mut self, event: &DiagnosticEvent) -> Result<(), DiagnosticSinkError>;
}

#[cfg(test)]
mod tests {
    use super::{DiagnosticCategory, DiagnosticEvent, DiagnosticEventFacts, DiagnosticLevel};

    const EXPLICIT_TEST_SEQUENCE: u64 = 7;

    #[test]
    fn event_rendering_uses_explicit_sequence_and_data() {
        let event = DiagnosticEvent::new(DiagnosticEventFacts {
            sequence: EXPLICIT_TEST_SEQUENCE,
            level: DiagnosticLevel::Warning,
            category: DiagnosticCategory::FileOperation,
            component: "Loader",
            message: "read failed",
            data: Some("denied".to_string()),
        });

        assert_eq!(
            event.render(),
            "[7] WARN FILE/Loader: read failed | Data: denied"
        );
    }

    #[test]
    fn event_rendering_omits_absent_data() {
        let event = DiagnosticEvent::new(DiagnosticEventFacts {
            sequence: 0,
            level: DiagnosticLevel::Info,
            category: DiagnosticCategory::UiComponentRender,
            component: "Table",
            message: "render",
            data: None,
        });

        assert_eq!(event.render(), "[0] INFO UI/Table: render");
    }
}
