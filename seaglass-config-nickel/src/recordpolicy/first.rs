const FIELD_MAPPINGS: &str = "mappings";
const FIELD_SOURCE_FIELD: &str = "source_field";
const FIELD_TARGET_FIELD: &str = "target_field";
const FIELD_TRANSFORMATION_TYPE: &str = "transformation_type";
const FIELD_PARAMS: &str = "params";
const FIELD_WHERE_CLAUSE: &str = "where_clause";
const FIELD_OUTPUT_MODE: &str = "output_mode";
const FIELD_VALIDATION: &str = "validation";
const FIELD_VALIDATION_RULES: &str = "validation_rules";
const FIELD_FIELD: &str = "field";
const FIELD_RULE: &str = "rule";
const FIELD_PATTERN: &str = "pattern";
const OUTPUT_MODE_REPLACE: &str = "Replace";
const OUTPUT_MODE_NEW_COLUMN: &str = "NewColumn";
const OUTPUT_MODE_CUSTOM_COLUMN: &str = "CustomColumn";
const OUTPUT_MODE_REPLACE_CANONICAL: &str = "replace";
const OUTPUT_MODE_NEW_COLUMN_CANONICAL: &str = "newcolumn";
const OUTPUT_MODE_CUSTOM_COLUMN_CANONICAL: &str = "customcolumn";
const TRANSFORM_SPLIT: &str = "Split";
const TRANSFORM_SUBSTRING: &str = "Substring";
const TRANSFORM_REGEX_REPLACE: &str = "RegexReplace";
const TRANSFORM_VALUE_MAP: &str = "ValueMap";
const TRANSFORM_FILL_NULL: &str = "FillNull";
const TRANSFORM_PARSE_DATE: &str = "ParseDate";
const TRANSFORM_FORMAT_DATE: &str = "FormatDate";
const TRANSFORM_CONCATENATE: &str = "Concatenate";
const TRANSFORM_RENAME_COLUMN: &str = "RenameColumn";
const TRANSFORM_ROUND: &str = "Round";
const TRANSFORM_ADD_DAYS: &str = "AddDays";
const VALIDATION_RULE_REGEX: &str = "regex";
const PARAM_DELIMITER: &str = "delimiter";
const PARAM_NEW_NAME: &str = "new_name";
const PARAM_INDEX: &str = "index";
const PARAM_START: &str = "start";
const PARAM_LENGTH: &str = "length";
const PARAM_PATTERN: &str = "pattern";
const PARAM_REPLACEMENT: &str = "replacement";
const PARAM_DEFAULT: &str = "default";
const PARAM_VALUE: &str = "value";
const PARAM_MAPPINGS: &str = "mappings";
const PARAM_FORMAT: &str = "format";
const PARAM_SEPARATOR: &str = "separator";
const PARAM_DECIMALS: &str = "decimals";
const PARAM_DAYS: &str = "days";
const NO_PARAM_NAMES: &[&str] = &[];
const SUBSTRING_REQUIRED_PARAMS: &[&str] = &[PARAM_START];
const SUBSTRING_ALLOWED_PARAMS: &[&str] = &[PARAM_START, PARAM_LENGTH];
const ADD_DAYS_REQUIRED_PARAMS: &[&str] = &[PARAM_DAYS];
const SPLIT_REQUIRED_PARAMS: &[&str] = &[PARAM_DELIMITER, PARAM_INDEX];
const SPLIT_ALLOWED_PARAMS: &[&str] = &[PARAM_DELIMITER, PARAM_INDEX];
const REGEX_REPLACE_REQUIRED_PARAMS: &[&str] = &[PARAM_PATTERN, PARAM_REPLACEMENT];
const REGEX_REPLACE_ALLOWED_PARAMS: &[&str] = &[PARAM_PATTERN, PARAM_REPLACEMENT];
const VALUE_MAP_REQUIRED_PARAMS: &[&str] = &[PARAM_MAPPINGS];
const VALUE_MAP_ALLOWED_PARAMS: &[&str] = &[PARAM_DEFAULT, PARAM_MAPPINGS];
const FILL_NULL_REQUIRED_PARAMS: &[&str] = &[PARAM_VALUE];
const DATE_REQUIRED_PARAMS: &[&str] = &[PARAM_FORMAT];
const DATE_ALLOWED_PARAMS: &[&str] = &[PARAM_FORMAT];
const CONCATENATE_ALLOWED_PARAMS: &[&str] = &[PARAM_SEPARATOR];
const RENAME_REQUIRED_PARAMS: &[&str] = &[PARAM_NEW_NAME];
const ROUND_REQUIRED_PARAMS: &[&str] = &[PARAM_DECIMALS];
const ROUND_ALLOWED_PARAMS: &[&str] = &[PARAM_DECIMALS];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappingContractFacts {
    pub mappings: Vec<MappingFact>,
    pub validation_rules: Vec<ValidationRuleFact>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappingFact {
    pub position: usize,
    pub source_fields: Vec<String>,
    pub target_field: Option<String>,
    pub transformation_type: Option<String>,
    pub params: std::collections::BTreeSet<String>,
    pub where_clause: Option<TextFact>,
    pub output_mode: Option<TextFact>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationRuleFact {
    pub position: usize,
    pub field: Option<String>,
    pub rule: Option<String>,
    pub pattern: Option<TextFact>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextFact {
    String(String),
    WrongType(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappingContractValidation {
    pub violations: Vec<MappingContractViolation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappingContractViolation {
    pub kind: MappingContractViolationKind,
    pub position: usize,
    pub field: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MappingContractViolationKind {
    BlankSourceField(String),
    BlankWhereClause,
    DuplicateTargetField {
        target_field: String,
        first_position: usize,
    },
    MissingTransformationParam {
        transformation_type: String,
        param: String,
    },
    UnexpectedTransformationParam {
        transformation_type: String,
        param: String,
    },
    UnsupportedOutputMode(String),
    ValidationRuleMissingField(String),
    RegexRuleMissingPattern(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ParamRule {
    required: &'static [&'static str],
    allowed: &'static [&'static str],
}

pub fn mapping_contract_facts_from_value(value: &serde_json::Value) -> MappingContractFacts {
    MappingContractFacts {
        mappings: mapping_facts(value),
        validation_rules: validation_rule_facts(value),
    }
}

pub fn validate_mapping_contract_value(value: &serde_json::Value) -> MappingContractValidation {
    let facts = mapping_contract_facts_from_value(value);
    validate_mapping_contract_facts(&facts)
}

pub fn validate_mapping_contract_facts(facts: &MappingContractFacts) -> MappingContractValidation {
    let mut violations = Vec::new();
    validate_mapping_fields(facts, &mut violations);
    validate_validation_rules(facts, &mut violations);
    MappingContractValidation { violations }
}

pub fn format_mapping_contract_violations(violations: &[MappingContractViolation]) -> String {
    violations
        .iter()
        .map(format_mapping_contract_violation)
        .collect::<Vec<_>>()
        .join("; ")
}

fn mapping_facts(value: &serde_json::Value) -> Vec<MappingFact> {
    value
        .get(FIELD_MAPPINGS)
        .and_then(serde_json::Value::as_array)
        .map(|mappings| mappings.iter().enumerate().map(mapping_fact).collect())
        .unwrap_or_default()
}

fn mapping_fact((position, value): (usize, &serde_json::Value)) -> MappingFact {
    let object = value.as_object();
    MappingFact {
        position,
        source_fields: source_fields(object),
        target_field: string_field(object, FIELD_TARGET_FIELD),
        transformation_type: string_field(object, FIELD_TRANSFORMATION_TYPE),
        params: param_keys(object),
        where_clause: text_field(object, FIELD_WHERE_CLAUSE),
        output_mode: text_field(object, FIELD_OUTPUT_MODE),
    }
}

fn source_fields(object: Option<&serde_json::Map<String, serde_json::Value>>) -> Vec<String> {
    let Some(source_field) = object.and_then(|fields| fields.get(FIELD_SOURCE_FIELD)) else {
        return Vec::new();
    };
    if let Some(source) = source_field.as_str() {
        return vec![source.to_string()];
    }
    source_field
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(std::string::ToString::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn param_keys(object: Option<&serde_json::Map<String, serde_json::Value>>) -> std::collections::BTreeSet<String> {
    object
        .and_then(|fields| fields.get(FIELD_PARAMS))
        .and_then(serde_json::Value::as_object)
        .map(|params| params.keys().cloned().collect())
        .unwrap_or_default()
}

fn validation_rule_facts(value: &serde_json::Value) -> Vec<ValidationRuleFact> {
    value
        .get(FIELD_VALIDATION)
        .and_then(|validation| validation.get(FIELD_VALIDATION_RULES))
        .and_then(serde_json::Value::as_array)
        .map(|rules| rules.iter().enumerate().map(validation_rule_fact).collect())
        .unwrap_or_default()
}

fn validation_rule_fact((position, value): (usize, &serde_json::Value)) -> ValidationRuleFact {
    let object = value.as_object();
    ValidationRuleFact {
        position,
        field: string_field(object, FIELD_FIELD),
        rule: string_field(object, FIELD_RULE),
        pattern: text_field(object, FIELD_PATTERN),
    }
}

fn string_field(object: Option<&serde_json::Map<String, serde_json::Value>>, field: &str) -> Option<String> {
    object
        .and_then(|fields| fields.get(field))
        .and_then(serde_json::Value::as_str)
        .map(std::string::ToString::to_string)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn text_field(object: Option<&serde_json::Map<String, serde_json::Value>>, field: &str) -> Option<TextFact> {
    object
        .and_then(|fields| fields.get(field))
        .map(|value| match value.as_str() {
            Some(text) => TextFact::String(text.to_string()),
            None => TextFact::WrongType(value_type_name(value).to_string()),
        })
}
