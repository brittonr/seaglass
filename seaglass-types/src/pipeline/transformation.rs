//! Transformation structures and factory methods

use crate::parsed::TransformationType;
use crate::validation::TransformationValidation;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Output mode for transformations
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum OutputMode {
    /// Replace the original column with the transformed value
    #[default]
    Replace,
    /// Create a new column with the transformed value
    NewColumn,
    /// Create a new column with a custom name
    CustomColumn(String),
}

/// Transformation definition
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Transformation {
    /// Transformation type
    #[serde(rename = "type")]
    pub type_name: TransformationType,

    /// Column to transform
    pub column: String,

    /// Transformation description
    pub description: String,

    /// Whether the transformation is enabled
    #[serde(default = "default_true")]
    pub enabled: bool,

    /// Transformation parameters
    #[serde(default = "default_none_params")]
    pub params: Option<HashMap<String, String>>,

    /// SQL-like WHERE clause for conditional transformations
    /// This is an alternative to specifying condition in params
    #[serde(default = "default_none_string")]
    pub where_clause: Option<String>,

    /// Output validation
    #[serde(default = "default_none_validation")]
    pub validate: Option<TransformationValidation>,

    /// Output mode - whether to replace column or create new one
    #[serde(default)]
    pub output_mode: OutputMode,

    /// Index for explicit ordering of transformations (required)
    pub index: u32,
}

impl Transformation {
    /// Creates a new transformation with the given type, column, and description.
    ///
    /// Note: For validation of inputs, use `validate_config()` after construction.
    /// This constructor allows empty strings to support runtime error handling patterns.
    /// `column` can be empty for data operations (Filter, Sort, Deduplicate, Export).
    pub fn new(type_name: &str, column: &str, description: &str) -> Self {
        // Tiger Style: Input validation is handled by validate_config() to allow
        // proper error handling rather than panicking. This supports test patterns
        // that verify the validation logic works correctly.

        let parsed_type_name: Result<_, std::convert::Infallible> = type_name.parse();
        let type_name = match parsed_type_name {
            Ok(parsed) => parsed,
            Err(never) => match never {},
        };

        Self {
            // FromStr is infallible — unknown names become Custom(s)
            type_name,
            column: column.to_string(),
            description: description.to_string(),
            enabled: true,
            params: None,
            where_clause: None,
            validate: None,
            output_mode: OutputMode::default(),
            index: 0,
        }
    }

    /// Add parameters to a transformation.
    pub fn with_params(mut self, params: HashMap<String, String>) -> Self {
        self.params = Some(params);
        self
    }

    /// Add validation to a transformation.
    pub fn with_validation(mut self, pattern: Option<String>, message: Option<String>) -> Self {
        self.validate = Some(TransformationValidation {
            pattern,
            message,
            custom: None,
        });
        self
    }

    /// Set the output mode for the transformation.
    pub fn with_output_mode(mut self, output_mode: OutputMode) -> Self {
        self.output_mode = output_mode;
        self
    }

    /// Set the WHERE clause for the transformation.
    pub fn with_where_clause(mut self, where_clause: String) -> Self {
        self.where_clause = Some(where_clause);
        self
    }

    /// Set the index for the transformation.
    pub fn with_index(mut self, index: u32) -> Self {
        self.index = index;
        self
    }

    /// Check if this transformation has parameters
    pub fn has_params(&self) -> bool {
        self.params.is_some()
    }

    /// Get a parameter value by name
    pub fn get_param(&self, name: &str) -> Option<&String> {
        self.params.as_ref()?.get(name)
    }

    /// Set a parameter value
    pub fn set_param(&mut self, name: String, value: String) {
        if let Some(ref mut params) = self.params {
            params.insert(name, value);
        } else {
            let mut params = HashMap::new();
            params.insert(name, value);
            self.params = Some(params);
        }
    }

    /// Remove a parameter
    pub fn remove_param(&mut self, name: &str) -> Option<String> {
        self.params.as_mut()?.remove(name)
    }

    /// Get all parameter names
    pub fn param_names(&self) -> Vec<String> {
        self.params
            .as_ref()
            .map(|p| p.keys().cloned().collect())
            .unwrap_or_default()
    }

    /// Check if transformation is conditional (has WHERE clause)
    pub fn is_conditional(&self) -> bool {
        self.where_clause.is_some()
    }

    /// Check if transformation creates a new column
    pub fn creates_new_column(&self) -> bool {
        matches!(
            self.output_mode,
            OutputMode::NewColumn | OutputMode::CustomColumn(_)
        )
    }

    /// Get the output column name
    pub fn get_output_column_name(&self) -> String {
        match &self.output_mode {
            OutputMode::Replace => self.column.clone(),
            OutputMode::NewColumn => format!("{}_{}", self.column, self.type_name.as_str()),
            OutputMode::CustomColumn(name) => name.clone(),
        }
    }

    /// Validate the transformation configuration
    pub fn validate_config(&self) -> Result<(), crate::errors::TransformationError> {
        use crate::errors::TransformationError;

        if let TransformationType::Custom(ref name) = self.type_name {
            if name.is_empty() {
                return Err(TransformationError::InvalidParameter {
                    parameter: "type_name".to_string(),
                    reason: "Transformation type cannot be empty".to_string(),
                });
            }
        }

        if self.column.is_empty() && !self.is_data_operation() {
            return Err(TransformationError::InvalidParameter {
                parameter: "column".to_string(),
                reason: "Column name cannot be empty for column transformations".to_string(),
            });
        }

        if self.description.is_empty() {
            return Err(TransformationError::InvalidParameter {
                parameter: "description".to_string(),
                reason: "Description cannot be empty".to_string(),
            });
        }

        Ok(())
    }

    /// Check if this is a data operation (doesn't require a specific column)
    pub fn is_data_operation(&self) -> bool {
        self.type_name.is_data_operation()
    }

    /// Create a copy of this transformation with a new index
    pub fn with_new_index(&self, new_index: u32) -> Self {
        let mut new_transform = self.clone();
        new_transform.index = new_index;
        new_transform
    }
}

// Explicit serde default helpers
fn default_true() -> bool {
    true
}

fn default_none_params() -> Option<HashMap<String, String>> {
    None
}

fn default_none_string() -> Option<String> {
    None
}

fn default_none_validation() -> Option<TransformationValidation> {
    None
}
