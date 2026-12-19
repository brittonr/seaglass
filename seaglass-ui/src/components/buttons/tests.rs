use super::*;

const EXTRA_CLASS: &str = "custom-button";

#[test]
fn button_variant_mapping_preserves_error_as_danger() {
    let variant = button_variant_to_meteorite(ButtonVariant::Error);

    assert_eq!(variant, met_core::Variant::Danger);
}

#[test]
fn button_size_mapping_preserves_large_size() {
    let size = button_size_to_meteorite(ButtonSize::Large);

    assert_eq!(size, met_core::Size::Lg);
}

#[test]
fn legacy_classes_include_variant_size_full_width_loading_and_extra_class() {
    let classes = button_legacy_classes(
        ButtonVariant::Primary,
        ButtonSize::Large,
        ButtonState {
            is_disabled: false,
            is_loading: true,
            is_full_width: true,
        },
        EXTRA_CLASS,
    );

    assert_eq!(
        classes,
        "btn btn-primary btn-lg btn--full-width cursor--wait custom-button"
    );
}

#[test]
fn legacy_classes_omit_empty_optional_classes() {
    let classes = button_legacy_classes(
        ButtonVariant::Secondary,
        ButtonSize::Medium,
        ButtonState {
            is_disabled: false,
            is_loading: false,
            is_full_width: false,
        },
        "",
    );

    assert_eq!(classes, "btn btn-secondary");
}

#[test]
fn button_disabled_when_disabled_or_loading() {
    assert!(button_disabled(ButtonState {
        is_disabled: true,
        is_loading: false,
        is_full_width: false,
    }));
    assert!(button_disabled(ButtonState {
        is_disabled: false,
        is_loading: true,
        is_full_width: false,
    }));
}

#[test]
fn button_enabled_when_not_disabled_or_loading() {
    assert!(!button_disabled(ButtonState {
        is_disabled: false,
        is_loading: false,
        is_full_width: false,
    }));
}

