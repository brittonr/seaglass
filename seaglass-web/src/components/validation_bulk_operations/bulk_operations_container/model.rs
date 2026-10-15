//! Pure bulk-operations container decisions.

use seaglass_validation_viewmodel::validation_service_types::{
    AdvancedValidationRule, DialogState, LibraryStats, MergeStrategy, RuleCollection,
    RuleExportFormat,
};

pub(super) type Rule = AdvancedValidationRule;
pub(super) type Dialog = DialogState;
pub(super) type Collection = RuleCollection;
pub(super) type Stats = LibraryStats;
pub(super) type ExportFormat = RuleExportFormat;

pub(super) fn detect_import_format(text: &str) -> ExportFormat {
    let trimmed = text.trim();
    if trimmed.starts_with('{') && has_nickel_object_marker(trimmed) {
        ExportFormat::Nickel
    } else if trimmed.starts_with('{') || trimmed.starts_with('[') {
        ExportFormat::Json
    } else {
        ExportFormat::Nickel
    }
}

pub(super) fn parse_merge_strategy(value: &str) -> MergeStrategy {
    match value {
        "replace" => MergeStrategy::Replace,
        "add_only" => MergeStrategy::AddOnly,
        "update_only" => MergeStrategy::UpdateOnly,
        _ => MergeStrategy::Merge,
    }
}

pub(super) fn collection_name(name: &str) -> Option<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub(super) fn should_render(is_panel_visible: bool) -> bool {
    is_panel_visible
}

pub(super) fn validate_rules(rules: &[Rule]) -> bool {
    rules.iter().all(|rule| !rule.id.is_empty())
}

fn has_nickel_object_marker(trimmed: &str) -> bool {
    trimmed.contains("rules =") || trimmed.contains("metadata =") || trimmed.contains("let ")
}

#[cfg(test)]
mod tests {
    #[test]
    fn detect_import_format_accepts_json_object() {
        assert_eq!(
            super::detect_import_format("{\"rules\": []}"),
            super::ExportFormat::Json
        );
    }

    #[test]
    fn detect_import_format_accepts_nickel_object() {
        assert_eq!(
            super::detect_import_format("{ rules = [] }"),
            super::ExportFormat::Nickel
        );
    }

    #[test]
    fn parse_merge_strategy_accepts_replace() {
        assert_eq!(
            super::parse_merge_strategy("replace"),
            super::MergeStrategy::Replace
        );
    }

    #[test]
    fn parse_merge_strategy_defaults_unknown_values_to_merge() {
        assert_eq!(
            super::parse_merge_strategy("unknown"),
            super::MergeStrategy::Merge
        );
    }

    #[test]
    fn collection_name_trims_non_empty_names() {
        assert_eq!(
            super::collection_name("  Quality  "),
            Some("Quality".to_string())
        );
    }

    #[test]
    fn collection_name_rejects_blank_names() {
        assert_eq!(super::collection_name("   "), None);
    }
}
