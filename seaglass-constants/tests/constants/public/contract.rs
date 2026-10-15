#![cfg_attr(dylint, feature(register_tool), register_tool(tigerstyle))]

const EXPECTED_PRIMARY_HEX: &str = "#FF6600";
const EXPECTED_BACKGROUND_HEX: &str = "#FFFFFF";
const EXPECTED_VALIDATION_ERROR_HEX: &str = "#FF5733";
const EXPECTED_VALIDATION_TAG_HEX: &str = "#FF0000";
const EXPECTED_WARNING_AMBER_HEX: &str = "#f59e0b";
const EXPECTED_WARNING_ORANGE_HEX: &str = "#f5a623";
const EXPECTED_ID_COLUMN: &str = "id";
const EXPECTED_STRING_TYPE: &str = "String";
const EXPECTED_CSV_EXTENSION: &str = "csv";
const EXPECTED_DELIMITER: &str = ",";
const EXPECTED_SPACING_MD: &str = "8px";
const EXPECTED_PADDING_BUTTON: &str = "6px 12px";
const EXPECTED_MAX_CACHE_STRING_LENGTH: usize = 64;
const EXPECTED_MIN_FLOATING_PANEL_WIDTH: f64 = 200.0;
const EXPECTED_DEFAULT_CACHE_DIR: &str = ".seaglass/cache";
const EXPECTED_PARSE_ERROR_TEXT: &str = "Failed to parse pipeline";
const EXPECTED_UI_SAVE_TEXT: &str = "Save";
const EXPECTED_REGEX_EMAIL_NAME: &str = "Email";
const EXPECTED_REGEX_EMAIL_PATTERN: &str = r"[\w\.-]+@[\w\.-]+\.\w+";
const EXPECTED_PRIMARY_CSS_VAR: &str = "var(--color-primary)";
const EXPECTED_SPACING_XL_CSS_VAR: &str = "var(--spacing-xl)";
const EXPECTED_RGBA_PRIMARY_HALF: &str = "rgba(255, 102, 0, 0.5)";
const INVALID_HEX: &str = "#bad";
const NON_HEX_SIX_DIGITS: &str = "#GGGGGG";
const OPAQUE_ALPHA: f32 = 1.0;
const HALF_ALPHA: f32 = 0.5;
const EXPECTED_INVALID_RGBA_FALLBACK: &str = "rgba(0, 0, 0, 1)";
include!("spacingowner.rs");

#[test]
fn generated_constant_values_match_public_contract() {
    assert_eq!(seaglass_constants::PRIMARY, EXPECTED_PRIMARY_HEX);
    assert_eq!(seaglass_constants::BACKGROUND, EXPECTED_BACKGROUND_HEX);
    assert_eq!(
        seaglass_constants::VALIDATION_ERROR,
        EXPECTED_VALIDATION_ERROR_HEX
    );
    assert_eq!(
        seaglass_constants::DEFAULT_TAG_COLOR,
        EXPECTED_VALIDATION_TAG_HEX
    );
    assert_eq!(
        seaglass_constants::VALIDATION_WARNING_HEX_AMBER,
        EXPECTED_WARNING_AMBER_HEX
    );
    assert_eq!(
        seaglass_constants::VALIDATION_WARNING_HEX_ORANGE,
        EXPECTED_WARNING_ORANGE_HEX
    );
    assert_eq!(seaglass_constants::COL_ID, EXPECTED_ID_COLUMN);
    assert_eq!(seaglass_constants::TYPE_STRING, EXPECTED_STRING_TYPE);
    assert_eq!(seaglass_constants::EXT_CSV, EXPECTED_CSV_EXTENSION);
    assert_eq!(seaglass_constants::DEFAULT_DELIMITER, EXPECTED_DELIMITER);
    assert_eq!(seaglass_constants::space::MD, EXPECTED_SPACING_MD);
    assert_eq!(seaglass_constants::padding::BUTTON, EXPECTED_PADDING_BUTTON);
    assert_eq!(
        seaglass_constants::MAX_CACHE_STRING_LENGTH,
        EXPECTED_MAX_CACHE_STRING_LENGTH
    );
}

#[test]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "the Rust test harness requires a non-const test entry point"
    )
)]
fn public_reexports_keep_stable_module_paths() {
    assert_eq!(
        seaglass_constants::colors::PRIMARY,
        seaglass_constants::PRIMARY
    );
    assert_eq!(
        seaglass_constants::data_constants::COL_ID,
        seaglass_constants::COL_ID
    );
    assert_eq!(
        seaglass_constants::config_constants::DEFAULT_CACHE_DIR,
        EXPECTED_DEFAULT_CACHE_DIR
    );
    assert_eq!(
        seaglass_constants::dimensions::MIN_FLOATING_PANEL_WIDTH,
        EXPECTED_MIN_FLOATING_PANEL_WIDTH
    );
    assert_eq!(
        seaglass_constants::error_messages::ERR_FAILED_PARSE_PIPELINE,
        EXPECTED_PARSE_ERROR_TEXT
    );
    assert!(seaglass_constants::regex_patterns::COMMON_PATTERNS
        .iter()
        .any(|pattern| pattern.name == EXPECTED_REGEX_EMAIL_NAME
            && pattern.pattern == EXPECTED_REGEX_EMAIL_PATTERN));
    assert_eq!(
        seaglass_constants::ui_constants::SAVE_TEXT,
        EXPECTED_UI_SAVE_TEXT
    );
    assert_eq!(
        seaglass_constants::css_variables::colors::PRIMARY,
        EXPECTED_PRIMARY_CSS_VAR
    );
    assert_eq!(
        seaglass_constants::css_variables::spacing::spacing::XL,
        EXPECTED_SPACING_XL_CSS_VAR
    );
    assert_eq!(
        seaglass_constants::BUTTON_PRIMARY,
        seaglass_constants::PRIMARY
    );
}

#[test]
fn color_helpers_convert_valid_hex_and_contrast() {
    assert_eq!(
        seaglass_constants::hex_to_rgba(seaglass_constants::PRIMARY, HALF_ALPHA),
        EXPECTED_RGBA_PRIMARY_HALF
    );
    assert_eq!(
        seaglass_constants::get_contrast_text_color(seaglass_constants::BACKGROUND),
        seaglass_constants::TEXT
    );
    assert_eq!(
        seaglass_constants::get_contrast_text_color(seaglass_constants::colors::SEVERITY_CRITICAL),
        seaglass_constants::TEXT_LIGHT
    );
}

#[test]
fn color_helpers_reject_malformed_hex_without_panicking() {
    assert_eq!(
        seaglass_constants::hex_to_rgba(INVALID_HEX, OPAQUE_ALPHA),
        EXPECTED_INVALID_RGBA_FALLBACK
    );
    assert_eq!(
        seaglass_constants::hex_to_rgba(NON_HEX_SIX_DIGITS, OPAQUE_ALPHA),
        EXPECTED_INVALID_RGBA_FALLBACK
    );
    assert_eq!(
        seaglass_constants::get_contrast_text_color(INVALID_HEX),
        seaglass_constants::TEXT
    );
    assert_eq!(
        seaglass_constants::get_contrast_text_color(NON_HEX_SIX_DIGITS),
        seaglass_constants::TEXT_LIGHT
    );
}

#[test]
fn spacing_owner_modules_preserve_public_imports() {
    assert_eq!(
        seaglass_constants::spacing::generated_owner::spacing::MD,
        EXPECTED_SPACING_MD
    );
    assert_eq!(
        seaglass_constants::spacing::spacing::MD,
        EXPECTED_SPACING_MD
    );
    assert_eq!(seaglass_constants::space::MD, EXPECTED_SPACING_MD);

    let owner_css = seaglass_constants::spacing::authored_owner::generate_css_variables();
    let compatibility_css = seaglass_constants::spacing::generate_css_variables();
    assert_eq!(owner_css, compatibility_css);
    assert!(compatibility_css.contains(EXPECTED_SPACING_MD_CSS_DECL));

    assert_eq!(
        validate_spacing_owner_contract(SpacingOwnerSources {
            generated_artifact: GENERATED_SPACING_ARTIFACT,
            nickel_source: SPACING_NICKEL_SOURCE,
            css_variables: &compatibility_css,
        }),
        Ok(())
    );
}

#[test]
fn spacing_owner_contract_rejects_drifted_facts() {
    let css_variables = seaglass_constants::spacing::generate_css_variables();

    assert_eq!(
        validate_spacing_owner_contract(SpacingOwnerSources {
            generated_artifact: "",
            nickel_source: SPACING_NICKEL_SOURCE,
            css_variables: &css_variables,
        }),
        Err(SpacingOwnerContractError::MissingGeneratedMarker)
    );

    let renamed_source = GENERATED_SPACING_ARTIFACT
        .replace(GENERATED_SPACING_SOURCE_PATH, DRIFTED_SPACING_SOURCE_PATH);
    assert_eq!(
        validate_spacing_owner_contract(SpacingOwnerSources {
            generated_artifact: &renamed_source,
            nickel_source: SPACING_NICKEL_SOURCE,
            css_variables: &css_variables,
        }),
        Err(SpacingOwnerContractError::MissingGeneratedSourcePath)
    );

    let stale_generated_value =
        GENERATED_SPACING_ARTIFACT.replace(GENERATED_SPACING_MD_DECL, DRIFTED_SPACING_MD_DECL);
    assert_eq!(
        validate_spacing_owner_contract(SpacingOwnerSources {
            generated_artifact: &stale_generated_value,
            nickel_source: SPACING_NICKEL_SOURCE,
            css_variables: &css_variables,
        }),
        Err(SpacingOwnerContractError::MissingGeneratedSpacingValue)
    );

    let stale_source_value =
        SPACING_NICKEL_SOURCE.replace(SOURCE_SPACING_MD_FACT, DRIFTED_SOURCE_SPACING_MD_FACT);
    assert_eq!(
        validate_spacing_owner_contract(SpacingOwnerSources {
            generated_artifact: GENERATED_SPACING_ARTIFACT,
            nickel_source: &stale_source_value,
            css_variables: &css_variables,
        }),
        Err(SpacingOwnerContractError::MissingSourceSpacingValue)
    );

    let stale_css_value =
        css_variables.replace(EXPECTED_SPACING_MD_CSS_DECL, DRIFTED_SPACING_MD_CSS_DECL);
    assert_eq!(
        validate_spacing_owner_contract(SpacingOwnerSources {
            generated_artifact: GENERATED_SPACING_ARTIFACT,
            nickel_source: SPACING_NICKEL_SOURCE,
            css_variables: &stale_css_value,
        }),
        Err(SpacingOwnerContractError::MissingCssSpacingValue)
    );
}
