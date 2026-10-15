//! Validation create-form state helpers.

use dioxus::prelude::{Signal, WritableExt};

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

pub(super) fn position_from_len(rule_count: usize) -> Option<u32> {
    u32::try_from(rule_count).ok()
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

pub(super) fn next_position_for_node(pipeline: &PipelineData, node_id: &str) -> Option<u32> {
    debug_assert!(!node_id.is_empty());
    let rule_count = pipeline
        .pipeline
        .iter()
        .find(|node| node.id == node_id)
        .map_or(0, |node| node.validations.len());
    position_from_len(rule_count)
}

pub(super) fn draft(
    values: &Values,
    next_index: u32,
) -> seaglass_validation_viewmodel::validation_form_logic::ValidationDraft<'_> {
    debug_assert!(!values.name.trim().is_empty());
    debug_assert!(!values.expression.trim().is_empty());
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

pub(super) fn reset(mut signals: ValueSignals) {
    signals.name.set(String::new());
    signals.description.set(String::new());
    signals.expression.set(String::new());
    signals.error_message.set(String::new());
    signals.mode.set(Mode::Warn);
    signals.color.set(String::new());
    signals.tags.set(String::new());
}

#[cfg(test)]
mod tests {
    const FIRST_POSITION: u32 = 0;
    const VALID_RULE_POSITION: u32 = 7;

    #[test]
    fn is_valid_accepts_required_fields() {
        let values = values("Age", "age > 0", "Age must be positive");

        assert!(super::is_valid(&values));
    }

    #[test]
    fn is_valid_rejects_missing_expression() {
        let values = values("Age", "", "Age must be positive");

        assert!(!super::is_valid(&values));
    }

    #[test]
    fn position_from_len_accepts_zero() {
        assert_eq!(super::position_from_len(0), Some(FIRST_POSITION));
    }

    #[test]
    fn draft_carries_next_index_and_tags() {
        let mut values = values("Age", "age > 0", "Age must be positive");
        values.tags = "required,range".to_string();
        let draft = super::draft(&values, VALID_RULE_POSITION);

        assert_eq!(draft.next_index, VALID_RULE_POSITION);
        assert_eq!(draft.tags_raw, "required,range");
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
