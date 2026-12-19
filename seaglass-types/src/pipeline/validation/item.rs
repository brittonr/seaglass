//! Individual validation structures modeled after transformations

use crate::validation::ValidationMode;
use serde::{Deserialize, Serialize};

/// Individual validation definition (similar to Transformation)
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Validation {
    /// Display name for the validation
    pub name: String,

    /// Validation description
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    /// SQL-like WHERE clause expression for this validation
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,

    /// Column name for column-specific validations
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,

    /// Severity level (error, warning, info)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub severity: Option<String>,

    /// Active status
    #[serde(default = "default_true")]
    pub active: bool,

    /// Where clause for conditional validation
    #[serde(skip_serializing_if = "Option::is_none")]
    pub where_clause: Option<String>,

    /// Whether the validation is enabled
    #[serde(default = "default_true")]
    pub enabled: bool,

    /// Error message to show when validation fails
    pub error_message: String,

    /// Validation mode (how to handle failures)
    #[serde(default)]
    pub mode: ValidationMode,

    /// Index for explicit ordering of validations
    #[serde(default)]
    pub index: u32,

    /// Hex color code for highlighting validation errors (e.g., "#FF5733")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,

    /// Tags for categorizing validations
    #[serde(default = "default_tags", skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

impl Validation {
    /// Creates a new validation
    pub fn new(name: &str, expression: &str, error_message: &str) -> Self {
        Self {
            name: name.to_string(),
            description: Some(String::new()),
            expression: Some(expression.to_string()),
            column: None,
            severity: Some("error".to_string()),
            active: true,
            where_clause: None,
            enabled: true,
            error_message: error_message.to_string(),
            mode: ValidationMode::default(),
            index: 0,
            color: None,
            tags: Vec::new(),
        }
    }

    /// Set the description
    pub fn with_description(mut self, description: &str) -> Self {
        self.description = Some(description.to_string());
        self
    }

    /// Set the validation mode
    pub fn with_mode(mut self, mode: ValidationMode) -> Self {
        self.mode = mode;
        self
    }

    /// Set the index
    pub fn with_index(mut self, index: u32) -> Self {
        self.index = index;
        self
    }

    /// Create a copy with a new index
    pub fn with_new_index(&self, new_index: u32) -> Self {
        let mut new_validation = self.clone();
        new_validation.index = new_index;
        new_validation
    }

    /// Set the color
    pub fn with_color(mut self, color: &str) -> Self {
        self.color = Some(color.to_string());
        self
    }

    /// Add a tag
    pub fn with_tag(mut self, tag: &str) -> Self {
        if !self.tags.contains(&tag.to_string()) {
            self.tags.push(tag.to_string());
        }
        self
    }

    /// Add multiple tags
    pub fn with_tags(mut self, tags: Vec<String>) -> Self {
        for tag in tags {
            if !self.tags.contains(&tag) {
                self.tags.push(tag);
            }
        }
        self
    }

    /// Check if validation has a specific tag
    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t == tag)
    }

    /// The rows this rule checks: its trimmed `where_clause`, or `None` when the rule
    /// checks every row. A row the clause does not select (false or NULL) passes.
    pub fn scope(&self) -> Option<&str> {
        self.where_clause
            .as_deref()
            .map(str::trim)
            .filter(|clause| !clause.is_empty())
    }

    /// Get the explicit color or the domain mode fallback.
    ///
    /// UI tag-color policy is applied by display owners, not by this domain type.
    pub fn get_display_color(&self) -> String {
        if let Some(color) = &self.color {
            return color.clone();
        }

        match &self.mode {
            ValidationMode::Fail | ValidationMode::Strict => "#FF5733".to_string(), // Red
            ValidationMode::Warn => "#FFA500".to_string(),                          // Orange
            ValidationMode::Collect => "#4169E1".to_string(),                       // Royal Blue
            ValidationMode::Skip => "#808080".to_string(),                          // Gray
        }
    }
}

// Explicit serde default helpers
fn default_true() -> bool {
    true
}

fn default_tags() -> Vec<String> {
    Vec::new()
}

/// Predefined color constants for common validation types
pub mod colors {
    pub const CRITICAL: &str = "#FF0000"; // Red
    pub const WARNING: &str = "#FFA500"; // Orange
    pub const INFO: &str = "#4169E1"; // Royal Blue
    pub const SUCCESS: &str = "#32CD32"; // Lime Green
    pub const DATA_QUALITY: &str = "#800080"; // Purple
    pub const BUSINESS_RULE: &str = "#4682B4"; // Steel Blue
    pub const PII: &str = "#FF6347"; // Tomato
    pub const SECURITY: &str = "#DC143C"; // Crimson
}

/// Common validation tags
pub mod tags {
    pub const CRITICAL: &str = "critical";
    pub const DATA_QUALITY: &str = "data-quality";
    pub const BUSINESS_RULE: &str = "business-rule";
    pub const PII: &str = "pii";
    pub const SECURITY: &str = "security";
    pub const REQUIRED: &str = "required";
    pub const FORMAT: &str = "format";
    pub const RANGE: &str = "range";
    pub const COMPLETENESS: &str = "completeness";

    /// Get the default color associated with a tag
    pub fn get_tag_color(tag: &str) -> Option<&'static str> {
        match tag {
            CRITICAL => Some(super::colors::CRITICAL),
            DATA_QUALITY => Some(super::colors::DATA_QUALITY),
            BUSINESS_RULE => Some(super::colors::BUSINESS_RULE),
            PII => Some(super::colors::PII),
            SECURITY => Some(super::colors::SECURITY),
            _ => None,
        }
    }
}

/// Tag-to-color mapping for automatic color assignment
pub struct TagColorMap {
    mappings: std::collections::HashMap<String, String>,
}

impl Default for TagColorMap {
    fn default() -> Self {
        let mut mappings = std::collections::HashMap::new();

        // Default tag colors
        mappings.insert(tags::CRITICAL.to_string(), colors::CRITICAL.to_string());
        mappings.insert(
            tags::DATA_QUALITY.to_string(),
            colors::DATA_QUALITY.to_string(),
        );
        mappings.insert(
            tags::BUSINESS_RULE.to_string(),
            colors::BUSINESS_RULE.to_string(),
        );
        mappings.insert(tags::PII.to_string(), colors::PII.to_string());
        mappings.insert(tags::SECURITY.to_string(), colors::SECURITY.to_string());

        // Additional semantic mappings
        mappings.insert("error".to_string(), colors::CRITICAL.to_string());
        mappings.insert("warning".to_string(), colors::WARNING.to_string());
        mappings.insert("info".to_string(), colors::INFO.to_string());
        mappings.insert("success".to_string(), colors::SUCCESS.to_string());

        Self { mappings }
    }
}

impl TagColorMap {
    /// Create a new tag color map with custom mappings
    pub fn new() -> Self {
        Self::default()
    }

    /// Add or update a tag-to-color mapping
    pub fn add_mapping(&mut self, tag: String, color: String) {
        self.mappings.insert(tag, color);
    }

    /// Get the color for a tag
    pub fn get_color(&self, tag: &str) -> Option<&String> {
        self.mappings.get(tag)
    }

    /// Create from a list of (tag, color) pairs
    pub fn from_pairs(pairs: Vec<(&str, &str)>) -> Self {
        let mut map = Self::new();
        for (tag, color) in pairs {
            map.add_mapping(tag.to_string(), color.to_string());
        }
        map
    }
}

/// Utility functions for working with validations
pub fn filter_validations_by_tag<'a>(
    validations: &'a [Validation],
    tag: &'a str,
) -> Vec<&'a Validation> {
    validations.iter().filter(|v| v.has_tag(tag)).collect()
}

pub fn filter_validations_by_tags<'a>(
    validations: &'a [Validation],
    tags: &'a [String],
) -> Vec<&'a Validation> {
    validations
        .iter()
        .filter(|v| tags.iter().any(|tag| v.has_tag(tag)))
        .collect()
}

pub fn get_validation_summary_by_tag(
    validations: &[Validation],
) -> std::collections::HashMap<String, u32> {
    let mut summary = std::collections::HashMap::new();

    for validation in validations {
        for tag in &validation.tags {
            *summary.entry(tag.clone()).or_insert(0u32) += 1;
        }
    }

    summary
}

/// Apply tag-based colors to validations that don't have explicit colors
pub fn apply_tag_colors(validations: &mut [Validation], color_map: &TagColorMap) {
    for validation in validations {
        if validation.color.is_none() {
            // Find the first tag that has a color mapping
            for tag in &validation.tags {
                if let Some(color) = color_map.get_color(tag) {
                    validation.color = Some(color.clone());
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Validation;

    #[test]
    fn authored_validations_accept_omitted_index_and_preserve_explicit_order() {
        let minimal: Validation =
            serde_json::from_str(r#"{"name":"positive","error_message":"Must be positive"}"#).unwrap();
        assert_eq!(minimal.index, 0);
        assert!(minimal.column.is_none());
        assert!(minimal.description.is_none());

        let ordered: Validation = serde_json::from_str(
            r#"{"name":"positive","error_message":"Must be positive","index":9}"#,
        ).unwrap();
        assert_eq!(ordered.index, 9);

        assert!(serde_json::from_str::<Validation>(r#"{"name":"positive"}"#).is_err());
    }
}
