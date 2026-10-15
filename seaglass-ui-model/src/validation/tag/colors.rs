//! Explicit UI policy for validation-tag colors.
//!
//! r[impl type-relocation.validation-tag-color-owner]

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

const HEX_COLOR_LENGTH: usize = 7;
const DEFAULT_TAG_COLOR_COUNT: usize = 19;

const DEFAULT_TAG_COLORS: [(&str, &str); DEFAULT_TAG_COLOR_COUNT] = [
    ("required", "#FF0000"),
    ("format", "#4169E1"),
    ("range", "#FFA500"),
    ("business-rule", "#9370DB"),
    ("data-quality", "#FF6347"),
    ("consistency", "#20B2AA"),
    ("completeness", "#FFD700"),
    ("accuracy", "#32CD32"),
    ("timeliness", "#FF1493"),
    ("uniqueness", "#00CED1"),
    ("critical", "#8B0000"),
    ("high", "#FF0000"),
    ("medium", "#FF8C00"),
    ("low", "#FFD700"),
    ("info", "#87CEEB"),
    ("financial", "#228B22"),
    ("personal-data", "#FF69B4"),
    ("compliance", "#4B0082"),
    ("security", "#DC143C"),
];

/// A validated UI policy for validation-tag colors.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
pub struct ValidationTagColorPolicy {
    /// Tag names mapped to six-digit hexadecimal colors.
    pub colors: HashMap<String, String>,
}

impl ValidationTagColorPolicy {
    /// Create an empty policy.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create the published default policy.
    pub fn with_defaults() -> Self {
        let colors = DEFAULT_TAG_COLORS
            .into_iter()
            .map(|(tag, color)| (tag.to_string(), color.to_string()))
            .collect();
        Self { colors }
    }

    /// Validate and construct a policy from serialized-compatible color data.
    pub fn from_colors(
        colors: HashMap<String, String>,
    ) -> Result<Self, ValidationTagColorPolicyError> {
        for (tag, color) in &colors {
            validate_entry(tag, color)?;
        }
        Ok(Self { colors })
    }

    /// Add or replace one validated color.
    pub fn set_color(
        &mut self,
        tag: &str,
        color: &str,
    ) -> Result<(), ValidationTagColorPolicyError> {
        validate_entry(tag, color)?;
        self.colors.insert(tag.to_string(), color.to_string());
        Ok(())
    }

    /// Return the configured color for a tag.
    pub fn get_color(&self, tag: &str) -> Option<&str> {
        self.colors.get(tag).map(String::as_str)
    }

    /// Consume the policy and return its serialized-compatible map.
    pub fn into_colors(self) -> HashMap<String, String> {
        self.colors
    }
}

/// Errors from validation-tag color policy construction.
#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum ValidationTagColorPolicyError {
    #[error("validation tag must not be empty")]
    EmptyTag,

    #[error("validation tag `{tag}` has invalid color `{color}`; expected #RRGGBB")]
    InvalidColor { tag: String, color: String },
}

fn validate_entry(tag: &str, color: &str) -> Result<(), ValidationTagColorPolicyError> {
    if tag.trim().is_empty() {
        return Err(ValidationTagColorPolicyError::EmptyTag);
    }
    if !is_hex_color(color) {
        return Err(ValidationTagColorPolicyError::InvalidColor {
            tag: tag.to_string(),
            color: color.to_string(),
        });
    }
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "Seaglass UI color-policy owner uses slice iteration and ASCII predicates that are not stable const APIs"
    )
)]
fn is_hex_color(color: &str) -> bool {
    let bytes = color.as_bytes();
    bytes.len() == HEX_COLOR_LENGTH
        && bytes.first() == Some(&b'#')
        && bytes[1..].iter().all(u8::is_ascii_hexdigit)
}

#[cfg(test)]
mod tests {
    use super::*;

    const REQUIRED_TAG: &str = "required";
    const REQUIRED_DEFAULT_COLOR: &str = "#FF0000";
    const CUSTOM_TAG: &str = "custom";
    const CUSTOM_COLOR: &str = "#123ABC";
    const UNKNOWN_TAG: &str = "unknown";

    #[test]
    fn default_policy_preserves_every_published_color() {
        let policy = ValidationTagColorPolicy::with_defaults();

        assert_eq!(policy.colors.len(), DEFAULT_TAG_COLOR_COUNT);
        assert_eq!(policy.get_color(REQUIRED_TAG), Some(REQUIRED_DEFAULT_COLOR));
        for (tag, color) in DEFAULT_TAG_COLORS {
            assert_eq!(policy.get_color(tag), Some(color));
        }
    }

    #[test]
    fn custom_policy_accepts_valid_overrides_and_unknown_lookup_is_none() {
        let mut policy = ValidationTagColorPolicy::new();
        policy
            .set_color(CUSTOM_TAG, CUSTOM_COLOR)
            .expect("a valid custom color must be accepted");

        assert_eq!(policy.get_color(CUSTOM_TAG), Some(CUSTOM_COLOR));
        assert_eq!(policy.get_color(UNKNOWN_TAG), None);
    }

    #[test]
    fn malformed_colors_and_empty_tags_fail_closed() {
        let mut policy = ValidationTagColorPolicy::new();
        for malformed in ["red", "#123", "#GGGGGG"] {
            assert!(matches!(
                policy.set_color(CUSTOM_TAG, malformed),
                Err(ValidationTagColorPolicyError::InvalidColor { .. })
            ));
        }
        assert!(matches!(
            policy.set_color("", CUSTOM_COLOR),
            Err(ValidationTagColorPolicyError::EmptyTag)
        ));
        assert!(policy.colors.is_empty());
    }

    #[test]
    fn policy_instances_do_not_share_overrides() {
        let mut first = ValidationTagColorPolicy::with_defaults();
        let second = ValidationTagColorPolicy::with_defaults();
        first
            .set_color(REQUIRED_TAG, CUSTOM_COLOR)
            .expect("the valid override must be accepted");

        assert_eq!(first.get_color(REQUIRED_TAG), Some(CUSTOM_COLOR));
        assert_eq!(second.get_color(REQUIRED_TAG), Some(REQUIRED_DEFAULT_COLOR));
    }

    #[test]
    fn deserialized_compatible_maps_require_validation() {
        let valid = HashMap::from([(CUSTOM_TAG.to_string(), CUSTOM_COLOR.to_string())]);
        let invalid = HashMap::from([(CUSTOM_TAG.to_string(), "blue".to_string())]);

        assert!(ValidationTagColorPolicy::from_colors(valid).is_ok());
        assert!(matches!(
            ValidationTagColorPolicy::from_colors(invalid),
            Err(ValidationTagColorPolicyError::InvalidColor { .. })
        ));
    }
}
