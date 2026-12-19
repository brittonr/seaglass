//! Legacy form CSS classes and widget size mappings.

pub(super) const fn input_size_to_meteorite(size: super::InputSize) -> met_core::Size {
    match size {
        super::InputSize::Small => met_core::Size::Sm,
        super::InputSize::Medium => met_core::Size::Md,
        super::InputSize::Large => met_core::Size::Lg,
    }
}

pub(super) fn form_group_classes(extra_class: &str) -> String {
    join_classes(&["form-group", extra_class])
}

pub(super) fn form_label_classes(is_required: bool, extra_class: &str) -> String {
    let required_class = if is_required {
        "form-label-required"
    } else {
        ""
    };
    join_classes(&["form-label", required_class, extra_class])
}

pub(super) fn form_input_classes(size: super::InputSize, has_error: bool, extra_class: &str) -> String {
    join_classes(&[
        "form-input",
        input_size_class(size),
        form_error_class(has_error),
        extra_class,
    ])
}

pub(super) fn form_select_classes(size: super::InputSize, has_error: bool, extra_class: &str) -> String {
    join_classes(&[
        "form-select",
        input_size_class(size),
        form_error_class(has_error),
        extra_class,
    ])
}

pub(super) fn form_textarea_classes(has_error: bool, extra_class: &str) -> String {
    join_classes(&["form-textarea", form_error_class(has_error), extra_class])
}

pub(super) fn form_checkbox_classes(extra_class: &str) -> String {
    join_classes(&["form-checkbox", extra_class])
}

pub(super) fn form_error_classes(extra_class: &str) -> String {
    join_classes(&["form-error-message", extra_class])
}

const fn input_size_class(size: super::InputSize) -> &'static str {
    match size {
        super::InputSize::Small => "form-input-sm",
        super::InputSize::Medium => "",
        super::InputSize::Large => "form-input-lg",
    }
}

fn form_error_class(has_error: bool) -> &'static str {
    if has_error { "form-input-error" } else { "" }
}

fn join_classes(classes: &[&str]) -> String {
    classes
        .iter()
        .copied()
        .filter(|class| !class.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXTRA_CLASS: &str = "custom-form";

    #[test]
    fn input_size_mapping_preserves_large_size() {
        assert_eq!(
            input_size_to_meteorite(super::super::InputSize::Large),
            met_core::Size::Lg
        );
    }

    #[test]
    fn form_label_classes_include_required_state() {
        assert_eq!(
            form_label_classes(true, EXTRA_CLASS),
            "form-label form-label-required custom-form"
        );
    }

    #[test]
    fn form_input_classes_include_size_error_and_extra_class() {
        assert_eq!(
            form_input_classes(super::super::InputSize::Large, true, EXTRA_CLASS),
            "form-input form-input-lg form-input-error custom-form"
        );
    }

    #[test]
    fn form_select_classes_omit_empty_optional_classes() {
        assert_eq!(
            form_select_classes(super::super::InputSize::Medium, false, ""),
            "form-select"
        );
    }
}
