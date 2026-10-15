//! Validation template service
//!
//! Functional core: pure validation rule template construction.

mod model;

pub use model::{
    CrossPipelineTemplate, DataQualityTemplate, RuleTemplate, StatisticalBounds, ValidationTemplate,
};

#[derive(thiserror::Error, Debug)]
pub enum ValidationTemplateError {
    #[error("Template not found: {0}")]
    TemplateNotFound(String),

    #[error("Template creation error: {0}")]
    Creation(String),

    #[error("Template validation error: {0}")]
    Validation(String),
}

/// Explicit identity for a rule created from a template.
pub struct TemplateRuleIdentity {
    pub rule_id: String,
    pub rule_name: String,
}

/// Service for managing validation rule templates
pub struct ValidationTemplateService {
    templates: std::collections::HashMap<String, ValidationTemplate>,
}

impl ValidationTemplateService {
    pub fn new() -> Self {
        let mut service = Self {
            templates: std::collections::HashMap::new(),
        };

        // Load default templates
        service.load_default_templates();
        service
    }

    fn sort_templates(mut templates: Vec<&ValidationTemplate>) -> Vec<&ValidationTemplate> {
        templates.sort_unstable_by(|left, right| {
            left.category
                .cmp(&right.category)
                .then_with(|| left.name.cmp(&right.name))
                .then_with(|| left.id.cmp(&right.id))
        });
        templates
    }

    /// Load default validation templates
    fn load_default_templates(&mut self) {
        let default_templates = vec![
            self.load_default_templates_data_quality(),
            self.load_default_templates_business_rule(),
            self.load_default_templates_schema_check(),
        ];

        for template in default_templates {
            self.templates.insert(template.id.clone(), template);
        }
    }

    /// Create default data quality template
    fn load_default_templates_data_quality(&self) -> ValidationTemplate {
        ValidationTemplate {
            id: "data_quality_basic".to_string(),
            name: "Basic Data Quality".to_string(),
            description: "Check for null values and basic data consistency".to_string(),
            category: "Data Quality".to_string(),
            rule_type: crate::definitions::RuleCategory::DataQuality,
            expression_template: "{{column}} IS NOT NULL".to_string(),
            parameters: vec!["column".to_string()],
            severity: "error".to_string(),
            tags: vec!["data-quality", "null-check"]
                .into_iter()
                .map(String::from)
                .collect(),
            rule_template: RuleTemplate {
                rule_type: crate::definitions::RuleCategory::DataQuality,
                severity: seaglass_kernel::validation::Severity::Error,
                execution_context: crate::advanced::ExecutionContext::PostExecution,
                data_quality_template: None,
                cross_pipeline_template: None,
                template_expression: None,
            },
        }
    }

    /// Create default business rule template
    fn load_default_templates_business_rule(&self) -> ValidationTemplate {
        ValidationTemplate {
            id: "business_rule_range".to_string(),
            name: "Range Validation".to_string(),
            description: "Validate that numeric values are within specified range".to_string(),
            category: "Business Rules".to_string(),
            rule_type: crate::definitions::RuleCategory::BusinessLogic,
            expression_template: "{{column}} >= {{min_value}} AND {{column}} <= {{max_value}}"
                .to_string(),
            parameters: vec![
                "column".to_string(),
                "min_value".to_string(),
                "max_value".to_string(),
            ],
            severity: "error".to_string(),
            tags: vec!["business-rule", "range", "numeric"]
                .into_iter()
                .map(String::from)
                .collect(),
            rule_template: RuleTemplate {
                rule_type: crate::definitions::RuleCategory::BusinessLogic,
                severity: seaglass_kernel::validation::Severity::Error,
                execution_context: crate::advanced::ExecutionContext::PostExecution,
                data_quality_template: None,
                cross_pipeline_template: None,
                template_expression: None,
            },
        }
    }

    /// Create default schema check template
    fn load_default_templates_schema_check(&self) -> ValidationTemplate {
        ValidationTemplate {
            id: "schema_type_check".to_string(),
            name: "Data Type Validation".to_string(),
            description: "Validate that columns have expected data types".to_string(),
            category: "Schema".to_string(),
            rule_type: crate::definitions::RuleCategory::Schema,
            expression_template: "typeof({{column}}) = '{{expected_type}}'".to_string(),
            parameters: vec!["column".to_string(), "expected_type".to_string()],
            severity: "error".to_string(),
            tags: vec!["schema", "type-check"]
                .into_iter()
                .map(String::from)
                .collect(),
            rule_template: RuleTemplate {
                rule_type: crate::definitions::RuleCategory::Schema,
                severity: seaglass_kernel::validation::Severity::Error,
                execution_context: crate::advanced::ExecutionContext::PostExecution,
                data_quality_template: None,
                cross_pipeline_template: None,
                template_expression: None,
            },
        }
    }

    /// Get a template by ID
    pub fn get_template(
        &self,
        template_id: &str,
    ) -> Result<&ValidationTemplate, ValidationTemplateError> {
        self.templates
            .get(template_id)
            .ok_or_else(|| ValidationTemplateError::TemplateNotFound(template_id.to_string()))
    }

    /// Get all templates
    pub fn get_all_templates(&self) -> Vec<&ValidationTemplate> {
        Self::sort_templates(self.templates.values().collect())
    }

    /// Get templates by category
    pub fn get_templates_by_category(&self, category: &str) -> Vec<&ValidationTemplate> {
        let templates = self
            .templates
            .values()
            .filter(|template| template.category == category)
            .collect();
        Self::sort_templates(templates)
    }

    /// Get templates by rule type
    pub fn get_templates_by_type(
        &self,
        rule_type: &crate::definitions::RuleCategory,
    ) -> Vec<&ValidationTemplate> {
        let templates = self
            .templates
            .values()
            .filter(|template| &template.rule_type == rule_type)
            .collect();
        Self::sort_templates(templates)
    }

    /// Create a rule from template with parameter substitution.
    ///
    /// Functional core: caller supplies both the rule ID and timestamp.
    pub fn create_rule_from_template(
        &self,
        template_id: &str,
        identity: TemplateRuleIdentity,
        parameters: std::collections::HashMap<String, String>,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<crate::criteria::AdvancedValidationRule, ValidationTemplateError> {
        let template = self.get_template(template_id)?;

        // Validate that all required parameters are provided
        for param in &template.parameters {
            if !parameters.contains_key(param) {
                return Err(ValidationTemplateError::Validation(format!(
                    "Missing required parameter: {param}"
                )));
            }
        }

        // Substitute parameters in expression template
        let mut expression = template.expression_template.clone();
        for (param, value) in &parameters {
            let placeholder = format!("{{{{{param}}}}}");
            expression = expression.replace(&placeholder, value);
        }

        Ok(crate::criteria::AdvancedValidationRule {
            id: identity.rule_id,
            name: identity.rule_name,
            description: template.description.clone(),
            rule_type: template.rule_type,
            severity: seaglass_kernel::validation::Severity::Error, // Would parse from template.severity
            enabled: true,
            created_at: now,
            updated_at: now,
            author: None,
            tags: template.tags.iter().cloned().collect(),
            custom_expression: None, // Would parse from expression
            data_quality_rule: None,
            cross_pipeline_rule: None,
            applies_to_nodes: vec![],
            applies_to_columns: vec![],
            execution_context: crate::advanced::ExecutionContext::PostExecution,
        })
    }

    /// Add a custom template
    pub fn add_template(
        &mut self,
        template: ValidationTemplate,
    ) -> Result<(), ValidationTemplateError> {
        if self.templates.contains_key(&template.id) {
            return Err(ValidationTemplateError::Validation(format!(
                "Template with ID '{}' already exists",
                template.id
            )));
        }

        self.templates.insert(template.id.clone(), template);
        Ok(())
    }

    /// Remove a template
    pub fn remove_template(
        &mut self,
        template_id: &str,
    ) -> Result<ValidationTemplate, ValidationTemplateError> {
        self.templates
            .remove(template_id)
            .ok_or_else(|| ValidationTemplateError::TemplateNotFound(template_id.to_string()))
    }

    /// Get available categories
    pub fn get_categories(&self) -> Vec<String> {
        let mut categories: Vec<_> = self
            .templates
            .values()
            .map(|t| t.category.clone())
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();
        categories.sort();
        categories
    }
}

impl Default for ValidationTemplateService {
    fn default() -> Self {
        Self::new()
    }
}
