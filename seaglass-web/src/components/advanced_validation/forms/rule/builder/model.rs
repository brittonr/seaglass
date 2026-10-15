use seaglass_validation_viewmodel::validation_service_types::{
    ExecutionContext, RuleCategory, Severity,
};

pub(super) const DESCRIPTION_ROWS: u32 = 3;

pub(super) fn parse_category(value: &str) -> RuleCategory {
    match value {
        "Custom" => RuleCategory::Custom,
        "DataQuality" => RuleCategory::DataQuality,
        "CrossPipeline" => RuleCategory::CrossPipeline,
        "Schema" => RuleCategory::Schema,
        "BusinessLogic" => RuleCategory::BusinessLogic,
        _ => RuleCategory::Custom,
    }
}

pub(super) fn parse_severity(value: &str) -> Severity {
    match value {
        "Critical" => Severity::Critical,
        "Error" => Severity::Error,
        "Warning" => Severity::Warning,
        "Info" => Severity::Info,
        _ => Severity::Warning,
    }
}

pub(super) fn parse_execution_context(value: &str) -> ExecutionContext {
    match value {
        "PreExecution" => ExecutionContext::PreExecution,
        "PostNode" => ExecutionContext::PostNode,
        "PostExecution" => ExecutionContext::PostExecution,
        "OnDataChange" => ExecutionContext::OnDataChange,
        _ => ExecutionContext::PostExecution,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parse_category_accepts_known_value() {
        assert_eq!(
            super::parse_category("DataQuality"),
            super::RuleCategory::DataQuality,
        );
    }

    #[test]
    fn parse_category_defaults_unknown_value() {
        assert_eq!(
            super::parse_category("not-a-category"),
            super::RuleCategory::Custom,
        );
    }

    #[test]
    fn parse_severity_accepts_known_value() {
        assert_eq!(super::parse_severity("Critical"), super::Severity::Critical,);
    }

    #[test]
    fn parse_severity_defaults_unknown_value() {
        assert_eq!(super::parse_severity("unknown"), super::Severity::Warning,);
    }

    #[test]
    fn parse_execution_context_accepts_known_value() {
        assert_eq!(
            super::parse_execution_context("PreExecution"),
            super::ExecutionContext::PreExecution,
        );
    }

    #[test]
    fn parse_execution_context_defaults_unknown_value() {
        assert_eq!(
            super::parse_execution_context("unknown"),
            super::ExecutionContext::PostExecution,
        );
    }
}
