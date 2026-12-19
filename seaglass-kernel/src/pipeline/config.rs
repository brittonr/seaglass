#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputMode {
    #[default]
    Replace,
    NewColumn,
    CustomColumn(alloc::string::String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ValidationMode {
    Strict,
    #[default]
    Warn,
    Collect,
    Skip,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct TransformationValidation {
    #[serde(default = "default_none_string")]
    pub pattern: Option<alloc::string::String>,
    #[serde(default = "default_none_string")]
    pub message: Option<alloc::string::String>,
    #[serde(default = "default_none_string")]
    pub custom: Option<alloc::string::String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct TransformationSpec {
    #[serde(rename = "type")]
    pub type_name: alloc::string::String,
    pub column: alloc::string::String,
    pub description: alloc::string::String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_none_params", deserialize_with = "deserialize_param_map")]
    pub params: Option<alloc::collections::BTreeMap<alloc::string::String, alloc::string::String>>,
    #[serde(default = "default_none_string")]
    pub where_clause: Option<alloc::string::String>,
    #[serde(default = "default_none_validation")]
    pub validate: Option<TransformationValidation>,
    #[serde(default)]
    pub output_mode: OutputMode,
    pub order: u32,
}

impl TransformationSpec {
    /// Parse this step as a validated `ProviderTransformSpec` when `type_name == "ProviderTransform"`.
    pub fn provider_transform(&self) -> Result<Option<ProviderTransformSpec>, &'static str> {
        if self.type_name != PROVIDER_TRANSFORM_TYPE_NAME {
            return Ok(None);
        }
        ProviderTransformSpec::from_transformation_spec(self).map(Some)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct ValidationSpec {
    pub name: alloc::string::String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<alloc::string::String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expression: Option<alloc::string::String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<alloc::string::String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub severity: Option<alloc::string::String>,
    #[serde(default = "default_true")]
    pub active: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub where_clause: Option<alloc::string::String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub error_message: alloc::string::String,
    #[serde(default)]
    pub mode: ValidationMode,
    pub order: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<alloc::string::String>,
    #[serde(
        default = "default_string_list",
        skip_serializing_if = "alloc::vec::Vec::is_empty"
    )]
    pub tags: alloc::vec::Vec<alloc::string::String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Metadata {
    #[serde(default = "default_empty_string")]
    pub name: alloc::string::String,
    #[serde(default = "default_empty_string")]
    pub version: alloc::string::String,
    #[serde(default = "default_empty_string")]
    pub created_at: alloc::string::String,
    #[serde(default = "default_description")]
    pub description: alloc::string::String,
    #[serde(default = "default_author")]
    pub author: alloc::string::String,
    #[serde(default = "default_string_list")]
    pub tags: alloc::vec::Vec<alloc::string::String>,
}

impl Default for Metadata {
    fn default() -> Self {
        Self {
            name: alloc::string::String::new(),
            version: alloc::string::String::new(),
            created_at: default_empty_string(),
            description: default_description(),
            author: default_author(),
            tags: default_string_list(),
        }
    }
}

