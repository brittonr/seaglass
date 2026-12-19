//! DTOs and Nickel document rendering helpers for declarative pipeline synthesis.

/// Canonical response schema version for synthesized pipelines.
pub const SYNTHESIS_SCHEMA_VERSION: &str = "seaglass.synthesized-pipeline.v1";

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

/// Declarative transform or validation intent for `POST /ai/synthesize`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum SynthesisOperation {
    Trim {
        column: String,
    },
    Uppercase {
        column: String,
    },
    FilterNonNull {
        column: String,
    },
    Cast {
        column: String,
        target_type: String,
    },
    ValidateNotNull {
        column: String,
        #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    ValidateRange {
        column: String,
        #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
        min: Option<f64>,
        #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
        max: Option<f64>,
        #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    Rename {
        column: String,
        new_name: String,
    },
    Select {
        #[serde(default = "default_empty_vec")]
        columns: Vec<String>,
    },
}

/// Structured synthesis intent request for `POST /ai/synthesize` and `seaglass_synthesize_pipeline`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SynthesizePipelineRequest {
    #[serde(default = "default_empty_vec")]
    pub input_columns: Vec<String>,
    #[serde(default = "default_empty_vec")]
    pub operations: Vec<SynthesisOperation>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub output_format: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub pipeline_name: Option<String>,
}

/// Verified synthesized Nickel pipeline response with BLAKE3 plan digest.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SynthesizePipelineResponse {
    pub schema_version: String,
    pub pipeline_ncl: String,
    pub plan_digest_b3: String,
    pub validation_passed: bool,
    #[serde(default = "default_empty_vec")]
    pub warnings: Vec<String>,
}

/// Errors returned when synthesis intent is invalid or strict Nickel validation fails.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SynthesisError {
    #[error("invalid synthesis intent: {reason}")]
    InvalidIntent { reason: String },
    #[error("synthesized pipeline failed strict Nickel validation: {reason}")]
    ValidationFailed { reason: String },
}

/// Accumulated Nickel snippets and synthesis warnings.
pub(crate) struct PipelineSnippets {
    pub transforms: Vec<String>,
    pub validations: Vec<String>,
    pub warnings: Vec<String>,
}

pub(crate) struct SimpleTransformSpec<'a> {
    pub op_type: &'a str,
    pub column: &'a str,
    pub description: &'a str,
}

pub(crate) struct RenameTransformSpec<'a> {
    pub column: &'a str,
    pub new_name: &'a str,
}

pub(crate) struct ValidationRuleSpec<'a> {
    pub name: &'a str,
    pub column: &'a str,
    pub expression: &'a str,
    pub error_message: &'a str,
}

pub(crate) struct NickelDocSpec<'a> {
    pub node_name: &'a str,
    pub output_format: &'a str,
}

impl PipelineSnippets {
    pub(crate) fn push_simple_transform(&mut self, spec: SimpleTransformSpec<'_>) {
        debug_assert_ne!(spec.op_type, "");
        debug_assert_ne!(spec.column, "");
        let idx = self.transforms.len();
        self.transforms.push(format!(
            "        {{\n          type = {},\n          column = {},\n          description = {},\n          enabled = true,\n          index = {idx},\n        }}",
            ncl_str(spec.op_type),
            ncl_str(spec.column),
            ncl_str(spec.description),
        ));
    }

    pub(crate) fn push_filter_transform(&mut self, col: &str) {
        debug_assert_ne!(col, "");
        let idx = self.transforms.len();
        let expr = format!("{col} IS NOT NULL");
        self.transforms.push(format!(
            "        {{\n          type = \"Filter\",\n          column = \"_row\",\n          description = {},\n          enabled = true,\n          where_clause = {},\n          index = {idx},\n        }}",
            ncl_str(&format!("Filter non-null {col}")),
            ncl_str(&expr),
        ));
        debug_assert!(self.transforms.len() > idx);
    }

    pub(crate) fn push_rename_transform(&mut self, spec: RenameTransformSpec<'_>) {
        debug_assert_ne!(spec.column, "");
        debug_assert_ne!(spec.new_name, "");
        let idx = self.transforms.len();
        self.transforms.push(format!(
            "        {{\n          type = \"RenameColumn\",\n          column = {},\n          description = {},\n          enabled = true,\n          params = {{ new_name = {} }},\n          index = {idx},\n        }}",
            ncl_str(spec.column),
            ncl_str(&format!("Rename {} to {}", spec.column, spec.new_name)),
            ncl_str(spec.new_name),
        ));
    }

    pub(crate) fn push_remove_columns_transform(&mut self, dropped: &[String]) {
        debug_assert_ne!(dropped.len(), 0);
        let idx = self.transforms.len();
        let json_list = serde_json::to_string(dropped).unwrap_or_else(|_| "[]".to_string());
        self.transforms.push(format!(
            "        {{\n          type = \"RemoveColumn\",\n          column = \"_row\",\n          description = \"Drop unselected columns\",\n          enabled = true,\n          params = {{ columns = {} }},\n          index = {idx},\n        }}",
            ncl_str(&json_list),
        ));
        debug_assert!(self.transforms.len() > idx);
    }

    pub(crate) fn push_reorder_columns_transform(&mut self, columns: &[String]) {
        debug_assert_ne!(columns.len(), 0);
        let idx = self.transforms.len();
        let order_json = serde_json::to_string(columns).unwrap_or_else(|_| "[]".to_string());
        self.transforms.push(format!(
            "        {{\n          type = \"ReorderColumns\",\n          column = \"_row\",\n          description = \"Select and order columns\",\n          enabled = true,\n          params = {{ column_order = {} }},\n          index = {idx},\n        }}",
            ncl_str(&order_json),
        ));
        debug_assert!(self.transforms.len() > idx);
    }

    pub(crate) fn push_validation_rule(&mut self, spec: ValidationRuleSpec<'_>) {
        debug_assert_ne!(spec.name, "");
        debug_assert_ne!(spec.expression, "");
        let idx = self.validations.len();
        self.validations.push(format!(
            "        {{\n          name = {},\n          description = {},\n          expression = {},\n          column = {},\n          severity = \"error\",\n          active = true,\n          enabled = true,\n          error_message = {},\n          index = {idx},\n        }}",
            ncl_str(spec.name),
            ncl_str(spec.error_message),
            ncl_str(spec.expression),
            ncl_str(spec.column),
            ncl_str(spec.error_message),
        ));
    }

    pub(crate) fn build_nickel_document(&self, doc: NickelDocSpec<'_>) -> String {
        debug_assert_ne!(doc.node_name, "");
        debug_assert_ne!(doc.output_format, "");
        let transforms_body = self.transforms.join(",\n");
        let validations_body = self.validations.join(",\n");
        format!(
            "{{\n  version = \"0.1.0\",\n  metadata = {{\n    name = {},\n    description = \"Synthesized declarative pipeline\",\n    author = \"seaglass-workbench\",\n  }},\n  io = {{\n    delimiter = \",\",\n    has_header = true,\n    input_files = [],\n    input_format = \"csv\",\n    output_format = {},\n  }},\n  pipeline = [\n    {{\n      id = \"synth_node_1\",\n      name = {},\n      input_source = \"original\",\n      transformations = [\n{}\n      ],\n      validations = [\n{}\n      ],\n    }},\n  ],\n}}\n",
            ncl_str(doc.node_name),
            ncl_str(doc.output_format),
            ncl_str(doc.node_name),
            transforms_body,
            validations_body,
        )
    }
}

fn ncl_str(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_string())
}
