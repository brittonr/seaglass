const ARRAY_ITEM_PARAMETER: &str = "[]";
#[cfg(feature = "registry-contracts")]
const TOP_LEVEL_COLUMN_FIELD: &str = "column";
#[cfg(feature = "registry-contracts")]
const TOP_LEVEL_INDEX_FIELD: &str = "index";
#[cfg(feature = "registry-contracts")]
const TOP_LEVEL_NEW_NAME_FIELD: &str = "new_name";
#[cfg(feature = "registry-contracts")]
const TOP_LEVEL_NEW_COLUMN_NAME_FIELD: &str = "new_column_name";
#[cfg(feature = "registry-contracts")]
const TOP_LEVEL_TARGET_COLUMN_FIELD: &str = "target_column";
#[cfg(feature = "registry-contracts")]
const TOP_LEVEL_WHERE_CLAUSE_FIELD: &str = "where_clause";
#[cfg(feature = "registry-contracts")]
const PARAM_CONDITION_FIELD: &str = "condition";
#[cfg(feature = "registry-contracts")]
const WILDCARD_TRANSFORMATION: &str = "*";

/// A single contract violation found during validation.
#[cfg(feature = "registry-contracts")]
#[derive(Debug, Clone)]
pub struct ContractViolation {
    /// Node ID containing the offending transformation.
    pub node_id: String,
    /// Transformation type name.
    pub transformation: String,
    /// Parameter name (empty for missing-params-level errors).
    pub parameter: String,
    /// Human-readable description.
    pub message: String,
}

#[cfg(feature = "registry-contracts")]
impl std::fmt::Display for ContractViolation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.parameter.is_empty() {
            write!(
                f,
                "[{}] {}: {}",
                self.node_id, self.transformation, self.message
            )
        } else {
            write!(
                f,
                "[{}] {}.{}: {}",
                self.node_id, self.transformation, self.parameter, self.message
            )
        }
    }
}

#[cfg(feature = "registry-contracts")]
const USIZE_LIMITS_MATCH_U32: bool = usize::BITS >= u32::BITS;

#[cfg(feature = "registry-contracts")]
struct U32Limit(u32);

#[cfg(feature = "registry-contracts")]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn limit_u32_to_usize(limit: U32Limit) -> usize {
    assert!(
        USIZE_LIMITS_MATCH_U32,
        "usize must be able to hold u32 limits"
    );
    match usize::try_from(limit.0) {
        Ok(value) => value,
        Err(_) => usize::MAX,
    }
}

#[cfg(feature = "registry-contracts")]
fn max_contract_output_entries_usize() -> usize {
    limit_u32_to_usize(U32Limit(
        seaglass_types::plugin_limits::MAX_CONTRACT_OUTPUT_ENTRIES,
    ))
}

#[cfg(feature = "registry-contracts")]
fn max_parameters_per_transformation_usize() -> usize {
    limit_u32_to_usize(U32Limit(
        seaglass_types::plugin_limits::MAX_PARAMETERS_PER_TRANSFORMATION,
    ))
}

#[cfg(feature = "registry-contracts")]
struct ValidationContext<'a> {
    node_id: &'a str,
    type_name: &'a str,
    param_name: &'a str,
}

#[cfg(feature = "registry-contracts")]
struct NumberValidation<'a> {
    context: ValidationContext<'a>,
    value: &'a serde_json::Value,
    min: Option<f64>,
    max: Option<f64>,
}

#[cfg(feature = "registry-contracts")]
struct IntegerValidation<'a> {
    context: ValidationContext<'a>,
    value: &'a serde_json::Value,
    min: Option<i64>,
    max: Option<i64>,
}

#[cfg(feature = "registry-contracts")]
struct TransformParamsValidation<'a> {
    node_id: &'a str,
    type_name: &'a str,
    transform: &'a serde_json::Value,
    metadata: &'a seaglass_registry_model::TransformationMetadata,
}

#[cfg(feature = "registry-contracts")]
struct RequiredParamFallback {
    transformation: &'static str,
    parameter: &'static str,
    top_level_fields: &'static [&'static str],
}

#[cfg(feature = "registry-contracts")]
struct ParameterAlias {
    transformation: &'static str,
    parameter: &'static str,
    param_fields: &'static [&'static str],
}

#[cfg(feature = "registry-contracts")]
const REQUIRED_PARAM_FALLBACKS: &[RequiredParamFallback] = &[
    RequiredParamFallback {
        transformation: WILDCARD_TRANSFORMATION,
        parameter: TOP_LEVEL_COLUMN_FIELD,
        top_level_fields: &[TOP_LEVEL_COLUMN_FIELD],
    },
    RequiredParamFallback {
        transformation: "RenameColumn",
        parameter: TOP_LEVEL_NEW_NAME_FIELD,
        top_level_fields: &[
            TOP_LEVEL_NEW_NAME_FIELD,
            TOP_LEVEL_NEW_COLUMN_NAME_FIELD,
            TOP_LEVEL_TARGET_COLUMN_FIELD,
        ],
    },
    RequiredParamFallback {
        transformation: "Split",
        parameter: TOP_LEVEL_INDEX_FIELD,
        top_level_fields: &[TOP_LEVEL_INDEX_FIELD],
    },
    RequiredParamFallback {
        transformation: WILDCARD_TRANSFORMATION,
        parameter: TOP_LEVEL_WHERE_CLAUSE_FIELD,
        top_level_fields: &[TOP_LEVEL_WHERE_CLAUSE_FIELD],
    },
];

#[cfg(feature = "registry-contracts")]
const PARAMETER_ALIASES: &[ParameterAlias] = &[
    ParameterAlias {
        transformation: "Filter",
        parameter: TOP_LEVEL_WHERE_CLAUSE_FIELD,
        param_fields: &[PARAM_CONDITION_FIELD],
    },
    // `parse_deduplicate_params` reads `subset` when `columns` is absent.
    ParameterAlias {
        transformation: "Deduplicate",
        parameter: "columns",
        param_fields: &["subset"],
    },
];

#[cfg(feature = "registry-contracts")]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn push_violation(
    violations: &mut Vec<ContractViolation>,
    context: &ValidationContext<'_>,
    message: String,
) {
    violations.push(ContractViolation {
        node_id: context.node_id.to_string(),
        transformation: context.type_name.to_string(),
        parameter: context.param_name.to_string(),
        message,
    });
}
