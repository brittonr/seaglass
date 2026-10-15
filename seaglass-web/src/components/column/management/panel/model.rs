pub(super) type Mode = seaglass_viewmodel::display::column_panel_logic::ColumnOperationMode;

pub(super) const SELECT_REQUIRED_MESSAGE: &str = "Please select at least one column";
pub(super) const APPLY_FAILURE_PREFIX: &str = "Failed to apply operation";

pub(super) fn prepare_operation(
    mode: &Mode,
    selected: &[String],
    available: &[String],
) -> Result<(seaglass_types::pipeline::Transformation, usize), String> {
    let is_reorder = matches!(mode, Mode::Reorder,);
    let columns = seaglass_viewmodel::display::column_type_logic::resolve_operation_columns(
        is_reorder, selected, available,
    );
    let column_count = columns.len();
    let transformation =
        seaglass_viewmodel::display::column_panel_logic::create_operation_transformation(
            mode, columns,
        )?;
    Ok((transformation, column_count))
}

pub(super) fn can_execute(selected: &std::collections::HashSet<String>, mode: &Mode) -> bool {
    !selected.is_empty() || matches!(mode, Mode::Reorder,)
}

pub(super) fn success_message(mode: &Mode, column_count: usize) -> String {
    format!(
        "Successfully applied {} operation to {} column(s)",
        seaglass_viewmodel::display::column_panel_logic::format_operation_name(mode),
        column_count,
    )
}

pub(super) fn failure_message(error: &crate::commands::CommandError) -> String {
    format!("{APPLY_FAILURE_PREFIX}: {error}")
}

#[cfg(test)]
mod tests {
    use super::Mode;

    const EMPTY_COUNT: usize = 0;
    const AVAILABLE_COUNT: usize = 2;

    fn sample_available() -> Vec<String> {
        vec!["alpha".to_string(), "beta".to_string()]
    }

    #[test]
    fn can_execute_accepts_selected_remove_operation() {
        let selected = std::collections::HashSet::from(["alpha".to_string()]);
        let mode = Mode::Remove;

        assert!(super::can_execute(&selected, &mode));
    }

    #[test]
    fn can_execute_rejects_empty_non_reorder_operation() {
        let selected = std::collections::HashSet::new();
        let mode = Mode::Remove;

        assert!(!super::can_execute(&selected, &mode));
    }

    #[test]
    fn can_execute_accepts_empty_reorder_operation() {
        let selected = std::collections::HashSet::new();
        let mode = Mode::Reorder;

        assert!(super::can_execute(&selected, &mode));
    }

    #[test]
    fn prepare_operation_uses_all_available_columns_for_reorder() {
        let selected = Vec::new();
        let available = sample_available();
        let mode = Mode::Reorder;
        let (_transformation, count) = super::prepare_operation(&mode, &selected, &available)
            .expect("reorder operation should prepare");

        assert_eq!(count, AVAILABLE_COUNT);
    }

    #[test]
    fn prepare_operation_rejects_no_operation_mode() {
        let selected = Vec::new();
        let available = sample_available();
        let mode = Mode::None;

        assert!(super::prepare_operation(&mode, &selected, &available).is_err());
    }

    #[test]
    fn success_message_includes_operation_and_count() {
        let mode = Mode::Remove;

        assert_eq!(
            super::success_message(&mode, EMPTY_COUNT),
            "Successfully applied Remove Columns operation to 0 column(s)",
        );
    }
}
