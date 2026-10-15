//! Pure transformation UI display and editor-routing decisions.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorKind {
    Filter,
    Conditional,
    Export,
    Dynamic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutputCopy {
    pub label_text: &'static str,
    pub button_class: &'static str,
    pub tooltip: &'static str,
    pub hint: &'static str,
}

pub fn editor_kind(type_name: &str) -> EditorKind {
    match type_name {
        "Filter" => EditorKind::Filter,
        "ConditionalTransform" | "ConditionalCast" | "ConditionalNull" => EditorKind::Conditional,
        "Export" => EditorKind::Export,
        _ => EditorKind::Dynamic,
    }
}

pub fn has_error(message: &str) -> bool {
    !message.is_empty()
}

pub fn default_output_mode(type_name: &str) -> &'static str {
    match type_name {
        "Filter" | "Sort" | "Deduplicate" => "replace",
        "Add" | "Subtract" | "Multiply" | "Divide" => "new_column",
        _ => "replace",
    }
}

pub fn output_copy(mode: &str) -> OutputCopy {
    match mode {
        "replace" => OutputCopy {
            label_text: "Replace Column",
            button_class: "btn btn-sm btn-secondary",
            tooltip: "Replace the original column with transformed values",
            hint: "This will rename/replace the original column",
        },
        "new_column" => OutputCopy {
            label_text: "New Column",
            button_class: "btn btn-sm btn-primary",
            tooltip: "Create a new column with transformed values",
            hint: "This will create a new column with the transformed values",
        },
        _ => OutputCopy {
            label_text: "Unknown",
            button_class: "btn btn-sm btn-secondary",
            tooltip: "Create a new column with transformed values",
            hint: "This will create a new column with the transformed values",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{default_output_mode, editor_kind, has_error, output_copy, EditorKind};

    #[test]
    fn editor_kind_routes_filter() {
        assert_eq!(editor_kind("Filter"), EditorKind::Filter);
    }

    #[test]
    fn editor_kind_routes_conditional_variants() {
        assert_eq!(editor_kind("ConditionalCast"), EditorKind::Conditional);
    }

    #[test]
    fn editor_kind_defaults_unknown_to_dynamic() {
        assert_eq!(editor_kind("Unknown"), EditorKind::Dynamic);
    }

    #[test]
    fn has_error_rejects_empty_message() {
        assert!(!has_error(""));
    }

    #[test]
    fn default_output_mode_accepts_filter_replace() {
        assert_eq!(default_output_mode("Filter"), "replace");
    }

    #[test]
    fn default_output_mode_accepts_math_new_column() {
        assert_eq!(default_output_mode("Add"), "new_column");
    }

    #[test]
    fn default_output_mode_rejects_unknown_to_replace_fallback() {
        assert_eq!(default_output_mode("Unknown"), "replace");
    }

    #[test]
    fn has_error_accepts_non_empty_message() {
        assert!(has_error("required"));
    }

    #[test]
    fn output_copy_describes_new_column() {
        let copy = output_copy("new_column");

        assert_eq!(copy.label_text, "New Column");
        assert!(copy.button_class.contains("primary"));
    }

    #[test]
    fn output_copy_defaults_unknown_mode() {
        let copy = output_copy("bogus");

        assert_eq!(copy.label_text, "Unknown");
    }
}
