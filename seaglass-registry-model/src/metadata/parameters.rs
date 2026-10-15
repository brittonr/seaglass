/// Types of parameters.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub enum ParameterType {
    String,
    Number { min: Option<f64>, max: Option<f64> },
    Integer { min: Option<i64>, max: Option<i64> },
    Boolean,
    Column,
    Regex,
    DateFormat,
    Enum { options: Vec<std::string::String> },
}

/// UI hints for parameter rendering.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub enum UiHint {
    TextField,
    NumberInput,
    Select,
    TextArea,
    DatePicker,
    ColumnSelector,
    MultiColumnSelector,
    RegexBuilder,
    Checkbox,
    SqlAutocomplete,
    SqlQueryEditor,
    FileInput,
    MappingEditor,
    ExpressionBuilder,
    AggregationBuilder,
}

/// Parameter validation rules.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub enum ParameterValidation {
    MinLength(u32),
    MaxLength(u32),
    Pattern(std::string::String),
    Custom(std::string::String),
}

/// Registry output modes (distinct from pipeline OutputMode).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum RegistryOutputMode {
    Replace,
    NewColumn,
    Filter,
    Sort,
}

/// Example usage of a transformation.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Example {
    pub input: std::string::String,
    pub params: std::collections::HashMap<std::string::String, std::string::String>,
    pub output: std::string::String,
    pub description: Option<std::string::String>,
}

/// Validation rules for transformations.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum ValidationRule {
    ColumnType(RegistryColumnType),
    ValidRegex(std::string::String),
    Custom(std::string::String),
}

/// Polars-free column type vocabulary for registry metadata validation hints.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub enum RegistryColumnType {
    String,
    Integer,
    Float,
    Boolean,
    Date,
    DateTime,
    Time,
    Duration,
    List,
    Struct,
    Object,
    Unknown,
    Custom(std::string::String),
}
