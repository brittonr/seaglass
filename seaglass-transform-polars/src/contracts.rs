//! Shared data-transformation parameter contracts.
//!
//! Functional core: parse and normalize data-operation parameters without I/O,
//! registry mutation, DataFrame access, or ambient state. Factories and
//! executors use these helpers so UI-created transformations and runtime
//! transformations agree on one contract while still accepting legacy shapes.

const PARAM_AGGREGATIONS: &str = "aggregations";
const PARAM_ASCENDING: &str = "ascending";
const PARAM_BY: &str = "by";
const PARAM_COLUMN: &str = "column";
const PARAM_COLUMNS: &str = "columns";
const PARAM_DESCENDING: &str = "descending";
const PARAM_GROUP_BY: &str = "group_by";
const PARAM_KEEP: &str = "keep";
const PARAM_NULLS_LAST: &str = "nulls_last";
const PARAM_SUBSET: &str = "subset";

const DEFAULT_ASCENDING: bool = true;
const DEFAULT_NULLS_LAST: bool = true;
const DEFAULT_KEEP: DeduplicateKeep = DeduplicateKeep::First;

const EMPTY_ASSIGNMENT_REASON: &str = "parameter assignment must not be empty";
const MALFORMED_ASSIGNMENT_REASON: &str = "expected key=value assignment";
const UNTERMINATED_STRING_REASON: &str = "unterminated quoted string";
const UNBALANCED_DELIMITER_REASON: &str = "unbalanced JSON delimiter";
const EMPTY_KEY_REASON: &str = "parameter key must not be empty";
const BOOLEAN_REASON: &str = "must be 'true' or 'false'";
const JSON_ARRAY_REASON: &str = "must be a valid JSON array";
const JSON_OBJECT_OR_ARRAY_REASON: &str = "must be a valid JSON array or object";

const VALID_AGGREGATION_FUNCTIONS: &[&str] = &[
    "sum",
    "avg",
    "mean",
    "min",
    "max",
    "count",
    "count_distinct",
    "stddev",
    "std",
    "variance",
    "var",
    "median",
    "first",
    "last",
];

/// Shared parameter-contract parsing error.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DataParamContractError {
    /// A required parameter is absent.
    #[error("missing transformation parameter `{parameter}`")]
    MissingParameter { parameter: String },

    /// A parameter is present but malformed or semantically invalid.
    #[error("invalid transformation parameter `{parameter}`: {reason}")]
    InvalidParameter { parameter: String, reason: String },
}

/// One normalized sort column configuration.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SortColumnSpec {
    pub column: String,
    #[serde(default)]
    pub descending: bool,
}

/// Normalized Sort parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortParams {
    pub columns: Vec<SortColumnSpec>,
    pub nulls_last: bool,
}

/// Deduplicate keep strategy independent of a concrete backend enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeduplicateKeep {
    First,
    Last,
    None,
}

impl DeduplicateKeep {
    /// Stable parameter spelling.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "deduplication keep modes are a closed serialized domain with explicit rejection for unknown wire values"
        )
    )]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::First => "first",
            Self::Last => "last",
            Self::None => "none",
        }
    }
}

/// Normalized Deduplicate parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeduplicateParams {
    pub columns: Vec<String>,
    pub keep: DeduplicateKeep,
}

/// One normalized aggregation configuration.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AggregationSpec {
    pub column: String,
    pub function: String,
    pub alias: String,
}

/// Normalized Aggregate parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AggregateParams {
    pub group_by: Vec<String>,
    pub aggregations: Vec<AggregationSpec>,
}

/// Normalized GroupBy parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupByParams {
    pub columns: Vec<String>,
    pub aggregations: Vec<AggregationSpec>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(untagged)]
enum SortColumnInput {
    Spec(SortColumnSpec),
    Column(String),
}

// Parse comma-delimited `key=value` factory parameters while respecting JSON
// arrays/objects and quoted strings.
include!("contracts/parsing.rs");
include!("contracts/assignments.rs");
include!("contracts/sorting.rs");
include!("contracts/aggregation.rs");
include!("contracts/errors.rs");

/// Validate `PadLeft`/`PadRight` parameters: a width up to 1,000,000 and exactly one
/// fill character.
pub fn parse_pad_params(
    params: &std::collections::HashMap<String, String>,
) -> Result<(u32, char), DataParamContractError> {
    use seaglass_types::errors::ParamValidationError;

    crate::implementations::text::manipulation::pad_configuration(params).map_err(|error| {
        match error {
            ParamValidationError::MissingParameter(parameter) => {
                DataParamContractError::MissingParameter { parameter }
            }
            ParamValidationError::InvalidParameter { parameter, message } => {
                DataParamContractError::InvalidParameter {
                    parameter,
                    reason: message,
                }
            }
            other => DataParamContractError::InvalidParameter {
                parameter: "params".to_string(),
                reason: other.to_string(),
            },
        }
    })
}

/// Number of capture groups a `pattern` defines, after `:name` shortcut expansion.
pub use crate::implementations::patterns::resolve_capture_group_count;

/// The capture group a `group` parameter selects, or the reason it cannot.
pub use crate::implementations::patterns::select_capture_group;

#[cfg(test)]
mod tests;
