//! Validation edit-form state helpers.

use dioxus::prelude::Signal;

pub(super) type Rule = seaglass_types::pipeline::Validation;
pub(super) type PipelineData = seaglass_types::pipeline::Pipeline;
pub(super) type Channel = crate::models::DataChannel;
pub(super) type History = crate::commands::CommandHistory;
pub(super) type Mode = seaglass_types::validation::ValidationMode;

#[derive(Clone, Copy)]
pub(super) struct ValueSignals {
    pub name: Signal<String>,
    pub description: Signal<String>,
    pub expression: Signal<String>,
    pub error_message: Signal<String>,
    pub mode: Signal<Mode>,
    pub color: Signal<String>,
    pub tags: Signal<String>,
}

pub(super) struct Values {
    pub name: String,
    pub description: String,
    pub expression: String,
    pub error_message: String,
    pub mode: Mode,
    pub color: String,
    pub tags: String,
}

pub(super) fn index_to_u64(index: usize) -> Option<u64> {
    u64::try_from(index).ok()
}

pub(super) fn position_from_index(index: usize) -> Option<u32> {
    u32::try_from(index).ok()
}

pub(super) fn read_values(signals: ValueSignals) -> Values {
    Values {
        name: (signals.name)(),
        description: (signals.description)(),
        expression: (signals.expression)(),
        error_message: (signals.error_message)(),
        mode: (signals.mode)(),
        color: (signals.color)(),
        tags: (signals.tags)(),
    }
}

pub(super) fn is_valid(values: &Values) -> bool {
    seaglass_validation_viewmodel::validation_form_logic::validate_form_inputs(
        &values.name,
        &values.expression,
        &values.error_message,
    )
    .is_ok()
}

pub(super) fn draft(
    values: &Values,
    next_index: u32,
) -> seaglass_validation_viewmodel::validation_form_logic::ValidationDraft<'_> {
    debug_assert!(!values.name.trim().is_empty());
    debug_assert!(!values.expression.trim().is_empty());
    debug_assert!(!values.error_message.trim().is_empty());
    seaglass_validation_viewmodel::validation_form_logic::ValidationDraft {
        name: &values.name,
        description: &values.description,
        expression: &values.expression,
        error_message: &values.error_message,
        mode: values.mode.clone(),
        color: &values.color,
        tags_raw: &values.tags,
        next_index,
    }
}

pub(super) fn mode_from_text(value: &str) -> Mode {
    match value {
        "Strict" => Mode::Strict,
        "Warn" => Mode::Warn,
        "Collect" => Mode::Collect,
        "Skip" => Mode::Skip,
        _ => Mode::Warn,
    }
}

#[cfg(test)]
mod tests {
    const EDIT_INDEX: usize = 3;
    const EDIT_INDEX_U64: u64 = 3;
    const EDIT_INDEX_U32: u32 = 3;

    #[test]
    fn index_to_u64_accepts_small_indices() {
        assert_eq!(super::index_to_u64(EDIT_INDEX), Some(EDIT_INDEX_U64));
    }

    #[test]
    fn position_from_index_accepts_small_indices() {
        assert_eq!(super::position_from_index(EDIT_INDEX), Some(EDIT_INDEX_U32));
    }

    #[test]
    fn is_valid_accepts_required_fields() {
        let values = values("Name", "x > 0", "bad x");

        assert!(super::is_valid(&values));
    }

    #[test]
    fn is_valid_rejects_missing_name() {
        let values = values("", "x > 0", "bad x");

        assert!(!super::is_valid(&values));
    }

    #[test]
    fn draft_carries_edit_index_and_mode() {
        let values = values("Name", "x > 0", "bad x");
        let draft = super::draft(&values, EDIT_INDEX_U32);

        assert_eq!(draft.next_index, EDIT_INDEX_U32);
        assert_eq!(draft.mode, super::Mode::Warn);
    }

    #[test]
    fn mode_from_text_defaults_unknown_values_to_warn() {
        assert_eq!(super::mode_from_text("unknown"), super::Mode::Warn);
    }

    fn values(name: &str, expression: &str, error_message: &str) -> super::Values {
        super::Values {
            name: name.to_string(),
            description: String::new(),
            expression: expression.to_string(),
            error_message: error_message.to_string(),
            mode: super::Mode::Warn,
            color: String::new(),
            tags: String::new(),
        }
    }
}
