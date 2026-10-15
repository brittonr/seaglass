use seaglass_validation_viewmodel::validation_service_types::{RuleCategory, Severity};

pub(super) fn parse_category(value: &str) -> Option<RuleCategory> {
    match value {
        "custom" => Some(RuleCategory::Custom),
        "data_quality" => Some(RuleCategory::DataQuality),
        "cross_pipeline" => Some(RuleCategory::CrossPipeline),
        "schema" => Some(RuleCategory::Schema),
        "business_logic" => Some(RuleCategory::BusinessLogic),
        _ => None,
    }
}

pub(super) fn parse_severity(value: &str) -> Option<Severity> {
    match value {
        "error" => Some(Severity::Error),
        "warning" => Some(Severity::Warning),
        "info" => Some(Severity::Info),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parse_category_accepts_known_value() {
        assert_eq!(
            super::parse_category("cross_pipeline"),
            Some(super::RuleCategory::CrossPipeline),
        );
    }

    #[test]
    fn parse_category_rejects_unknown_value() {
        assert_eq!(super::parse_category("unknown"), None);
    }

    #[test]
    fn parse_severity_accepts_known_value() {
        assert_eq!(
            super::parse_severity("warning"),
            Some(super::Severity::Warning),
        );
    }

    #[test]
    fn parse_severity_rejects_unknown_value() {
        assert_eq!(super::parse_severity("critical"), None);
    }
}
