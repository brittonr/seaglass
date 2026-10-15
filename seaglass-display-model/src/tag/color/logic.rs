//! Pure logic for managing validation tag colors.
//!
//! Functional core: no side effects, easily testable.

/// Inputs for adding or updating a validation tag color.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "Seaglass display-model owner preserves the published TagColorUpdate compatibility name"
    )
)]
pub struct TagColorUpdate<'a> {
    pub tag: &'a str,
    pub color: &'a str,
}

/// Add one validated tag color mapping.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "Seaglass display-model owner preserves the published add_tag_color compatibility name"
    )
)]
pub fn add_tag_color(
    colors: &std::collections::HashMap<String, String>,
    update: TagColorUpdate<'_>,
) -> Result<
    std::collections::HashMap<String, String>,
    seaglass_ui_model::ValidationTagColorPolicyError,
> {
    let mut policy = seaglass_ui_model::ValidationTagColorPolicy::from_colors(colors.clone())?;
    policy.set_color(update.tag.trim(), update.color)?;
    Ok(policy.into_colors())
}

/// Validate that a tag name is non-empty after trimming.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "Seaglass display-model owner preserves the published validate_tag_name compatibility name"
    )
)]
pub fn validate_tag_name(tag: &str) -> bool {
    !tag.trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_TAG: &str = "urgent";
    const VALID_COLOR: &str = "#ff0000";
    const UPDATED_COLOR: &str = "#00ff00";
    const WHITESPACE_TAG: &str = "  urgent  ";
    const EMPTY_TAG: &str = "";
    const ONLY_WHITESPACE_TAG: &str = "   ";
    const INVALID_COLOR: &str = "red";

    #[test]
    fn add_tag_color_accepts_valid_input() {
        let colors = std::collections::HashMap::new();
        let result = add_tag_color(
            &colors,
            TagColorUpdate {
                tag: VALID_TAG,
                color: VALID_COLOR,
            },
        )
        .expect("valid tag should produce an updated map");

        assert_eq!(result[VALID_TAG], VALID_COLOR);
    }

    #[test]
    fn add_tag_color_trims_whitespace() {
        let colors = std::collections::HashMap::new();
        let result = add_tag_color(
            &colors,
            TagColorUpdate {
                tag: WHITESPACE_TAG,
                color: VALID_COLOR,
            },
        )
        .expect("trimmed tag should produce an updated map");

        assert!(result.contains_key(VALID_TAG));
    }

    #[test]
    fn add_tag_color_rejects_empty_input() {
        let colors = std::collections::HashMap::new();

        assert!(matches!(
            add_tag_color(
                &colors,
                TagColorUpdate {
                    tag: EMPTY_TAG,
                    color: VALID_COLOR,
                },
            ),
            Err(seaglass_ui_model::ValidationTagColorPolicyError::EmptyTag)
        ));
    }

    #[test]
    fn add_tag_color_rejects_whitespace_input() {
        let colors = std::collections::HashMap::new();

        assert!(matches!(
            add_tag_color(
                &colors,
                TagColorUpdate {
                    tag: ONLY_WHITESPACE_TAG,
                    color: VALID_COLOR,
                },
            ),
            Err(seaglass_ui_model::ValidationTagColorPolicyError::EmptyTag)
        ));
    }

    #[test]
    fn add_tag_color_rejects_malformed_color() {
        let colors = std::collections::HashMap::new();

        assert!(matches!(
            add_tag_color(
                &colors,
                TagColorUpdate {
                    tag: VALID_TAG,
                    color: INVALID_COLOR,
                },
            ),
            Err(seaglass_ui_model::ValidationTagColorPolicyError::InvalidColor { .. })
        ));
    }

    #[test]
    fn add_tag_color_overwrites_existing() {
        let mut colors = std::collections::HashMap::new();
        colors.insert(VALID_TAG.to_string(), VALID_COLOR.to_string());
        let result = add_tag_color(
            &colors,
            TagColorUpdate {
                tag: VALID_TAG,
                color: UPDATED_COLOR,
            },
        )
        .expect("valid replacement should produce an updated map");

        assert_eq!(result[VALID_TAG], UPDATED_COLOR);
    }

    #[test]
    fn validate_tag_name_accepts_valid_input() {
        assert!(validate_tag_name(VALID_TAG));
    }

    #[test]
    fn validate_tag_name_rejects_empty_input() {
        assert!(!validate_tag_name(EMPTY_TAG));
    }

    #[test]
    fn validate_tag_name_rejects_whitespace_input() {
        assert!(!validate_tag_name(ONLY_WHITESPACE_TAG));
    }
}
