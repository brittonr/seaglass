//! Steel scripted-transformation runtime adapter.
//!
//! This adapter owns durable-spec mapping, cache/provenance identity,
//! output-contract materialization, and the explicit evaluator shell around the
//! `seaglass-steel` boundary. The deterministic cores parse only caller-provided
//! durable transformation parameters and Steel values; they do not touch files,
//! clocks, networks, process state, or the Steel VM.

// thiserror derives `Self { source }` from a `#[from] source` field declaration; the
// generated initializers trip `redundant_field_names` at the field's span.
#![allow(clippy::redundant_field_names)]

use super::table::{RuntimeColumn, RuntimeTable, RuntimeTableError, RuntimeValue};
use seaglass_kernel::pipeline::{PipelineSpec, TransformationSpec};
use seaglass_steel::request_owner::{
    evaluate_request, SteelEvalOptions, SteelEvalRequest, SteelTransformationSpec,
};
use seaglass_steel::value_owner::{
    SteelBoundaryError, SteelEvalResult, SteelOutputContract, SteelScalarType, SteelValue,
    STEEL_EVALUATOR_VERSION,
};
use std::collections::BTreeMap;
use thiserror::Error;

const PARAM_ID: &str = "id";
const PARAM_SCRIPT: &str = "script";
const PARAM_INPUTS_JSON: &str = "inputs_json";
const PARAM_OUTPUT_CONTRACT_JSON: &str = "output_contract_json";
const PARAM_PRELUDE_VERSION: &str = "prelude_version";
const PARAM_MAX_SCRIPT_BYTES: &str = "max_script_bytes";
const PARAM_MAX_INPUT_ROWS: &str = "max_input_rows";
const PARAM_MAX_OUTPUT_ROWS: &str = "max_output_rows";
const PARAM_MAX_VALUE_DEPTH: &str = "max_value_depth";

const STEEL_TRANSFORMATION_TYPE_NAMES: &[&str] = &[
    "SteelLisp",
    "SteelScript",
    "SteelScriptedTransformation",
    "steel-lisp",
    "steel-script",
    "steel-scripted-transformation",
];

/// Declared schema identity for one Steel scripted transformation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeSteelDeclaredSchemaIdentity {
    /// Stable fingerprint for the explicit input schema.
    pub input_schema_fingerprint: String,
    /// Stable canonical input schema text used for diagnostics/provenance.
    pub input_schema: String,
    /// Stable fingerprint for the declared output schema.
    pub output_schema_fingerprint: String,
    /// Stable canonical output schema text used for diagnostics/provenance.
    pub output_schema: String,
}

/// Cache/provenance identity for one enabled Steel scripted transformation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeSteelTransformationIdentity {
    /// Durable node id that owned the Steel transformation.
    pub node_id: String,
    /// Stable transformation id from the Steel boundary spec.
    pub transformation_id: String,
    /// Durable transformation order within the node.
    pub transformation_order: u32,
    /// Script fingerprint reported by the Steel boundary request.
    pub script_fingerprint: String,
    /// Declared input/output schema identity.
    pub declared_schemas: RuntimeSteelDeclaredSchemaIdentity,
    /// Evaluator implementation identity.
    pub evaluator_version: String,
    /// Allowlisted prelude version requested by the durable transformation.
    pub prelude_version: String,
    /// Request-scoped runtime extension policy fingerprint.
    pub policy_fingerprint: String,
    /// Combined cache/provenance identity for stale-replay prevention.
    pub cache_identity_fingerprint: String,
}

/// Deterministic conversion fact for one enabled Steel transformation.
#[derive(Debug, Clone, PartialEq)]
pub struct PreparedSteelTransformation {
    /// Durable node id that owns the Steel transformation.
    pub node_id: String,
    /// Stable transformation id from the Steel boundary spec.
    pub transformation_id: String,
    /// Durable transformation order within the node.
    pub transformation_order: u32,
    /// Cache/provenance identity for this prepared request.
    pub identity: RuntimeSteelTransformationIdentity,
    /// Boundary request ready for the adapter-owned evaluator shell.
    pub request: SteelEvalRequest,
    /// Declared output contract used to materialize a boundary result.
    pub output_contract: SteelOutputContract,
}

/// Result of one enabled Steel transformation evaluation at the runtime boundary.
#[derive(Debug, Clone, PartialEq)]
pub struct EvaluatedSteelTransformation {
    /// Durable node id that owned the Steel transformation.
    pub node_id: String,
    /// Stable transformation id from the Steel boundary spec.
    pub transformation_id: String,
    /// Durable transformation order within the node.
    pub transformation_order: u32,
    /// Cache/provenance identity for this evaluation.
    pub identity: RuntimeSteelTransformationIdentity,
    /// Declared output contract used to materialize the boundary result.
    pub output_contract: SteelOutputContract,
    /// Boundary evaluation result returned by `seaglass-steel`.
    pub result: SteelEvalResult,
}

/// Errors returned while mapping or evaluating a runtime Steel transformation.
#[derive(Debug, Error)]
pub enum SteelRuntimeExecutionError {
    /// Durable transformation could not be mapped into a Steel boundary request.
    #[error(
        "failed to map Steel transformation '{node_id}' order {transformation_order}: {source}"
    )]
    Mapping {
        /// Durable node id that owned the failed transformation.
        node_id: String,
        /// Durable transformation order within the node.
        transformation_order: u32,
        /// Structured mapping failure.
        #[source]
        source: SteelRequestMappingError,
    },
    /// `seaglass-steel` rejected or failed evaluation of the mapped request.
    #[error(
        "failed to evaluate Steel transformation '{transformation_id}' on node '{node_id}': {source}"
    )]
    Evaluation {
        /// Durable node id that owned the failed transformation.
        node_id: String,
        /// Stable transformation id from the Steel boundary spec.
        transformation_id: String,
        /// Durable transformation order within the node.
        transformation_order: u32,
        /// Structured Steel boundary failure.
        #[source]
        source: SteelBoundaryError,
    },
    /// Steel result could not be converted into a runtime table.
    #[error(
        "failed to materialize Steel transformation '{transformation_id}' on node '{node_id}': {source}"
    )]
    Materialization {
        /// Durable node id that owned the failed transformation.
        node_id: String,
        /// Stable transformation id from the Steel boundary spec.
        transformation_id: String,
        /// Durable transformation order within the node.
        transformation_order: u32,
        /// Structured materialization failure.
        #[source]
        source: SteelMaterializationError,
    },
}

/// Errors returned while converting a Steel boundary result into a runtime table.
#[derive(Debug, Error)]
pub enum SteelMaterializationError {
    /// Scalar contract received a non-scalar value.
    #[error("Steel scalar result cannot materialize from value shape '{actual_shape}'")]
    UnsupportedScalarShape { actual_shape: &'static str },
    /// Row contract received a non-row value.
    #[error("Steel row result cannot materialize from value shape '{actual_shape}'")]
    UnsupportedRowShape { actual_shape: &'static str },
    /// Table contract received a non-list value.
    #[error("Steel table result cannot materialize from value shape '{actual_shape}'")]
    UnsupportedTableShape { actual_shape: &'static str },
    /// Table row was not represented as a row/object value.
    #[error("Steel table row {row_index} cannot materialize from value shape '{actual_shape}'")]
    UnsupportedTableRowShape {
        /// Zero-based row index.
        row_index: usize,
        /// Observed Steel value shape.
        actual_shape: &'static str,
    },
    /// Declared output column was absent from a row/table value.
    #[error("Steel result is missing declared output column '{column}'")]
    MissingColumn { column: String },
    /// Value type did not match the declared scalar type.
    #[error("Steel result column '{column}' expected {expected_type} but received {actual_shape}")]
    TypeMismatch {
        /// Output column name.
        column: String,
        /// Declared scalar type.
        expected_type: &'static str,
        /// Observed Steel value shape.
        actual_shape: &'static str,
    },
    /// Runtime table construction rejected the materialized columns.
    #[error("Steel result produced an invalid runtime table: {source}")]
    RuntimeTable {
        /// Runtime table construction failure.
        #[from]
        source: RuntimeTableError,
    },
}

/// Errors returned while mapping a durable transformation into a Steel request.
#[derive(Debug, Error)]
pub enum SteelRequestMappingError {
    /// Transformation type is not the reserved Steel scripted transformation type.
    #[error("transformation type '{type_name}' is not a Steel scripted transformation")]
    UnsupportedTransformationType { type_name: String },
    /// Durable transformation parameter map is absent.
    #[error("Steel transformation requires params containing '{missing_key}'")]
    MissingParams { missing_key: &'static str },
    /// Required durable parameter is absent or empty.
    #[error("Steel transformation requires non-empty param '{key}'")]
    MissingParam { key: &'static str },
    /// JSON parameter could not be decoded into the expected Seaglass-owned type.
    #[error("Steel transformation param '{key}' is invalid JSON: {reason}")]
    InvalidJsonParam { key: &'static str, reason: String },
    /// Numeric option parameter could not be decoded.
    #[error("Steel transformation param '{key}' must be a positive integer: {value}")]
    InvalidIntegerParam { key: &'static str, value: String },
    /// Parsed boundary request failed `seaglass-steel` validation.
    #[error("Steel transformation request validation failed: {source}")]
    Boundary {
        #[from]
        source: SteelBoundaryError,
    },
}

/// Return whether a durable transformation type is reserved for Steel scripted transformations.
pub fn is_steel_durable_transformation_type(type_name: &str) -> bool {
    STEEL_TRANSFORMATION_TYPE_NAMES
        .iter()
        .any(|reserved| type_name.eq_ignore_ascii_case(reserved))
}

/// Map a durable pipeline transformation into a validated `seaglass-steel` spec.
///
/// Required params:
/// - `script`: Steel source text.
/// - `inputs_json`: JSON object matching `BTreeMap<String, SteelValue>`.
/// - `output_contract_json`: JSON value matching `SteelOutputContract`.
///
/// Optional params:
/// - `id`: stable transformation id. Defaults to `type:column:order`.
/// - `prelude_version`, `max_script_bytes`, `max_input_rows`,
///   `max_output_rows`, `max_value_depth`.
pub fn steel_transformation_from_durable_spec(
    transformation: &TransformationSpec,
) -> Result<SteelTransformationSpec, SteelRequestMappingError> {
    if !is_steel_durable_transformation_type(&transformation.type_name) {
        return Err(SteelRequestMappingError::UnsupportedTransformationType {
            type_name: transformation.type_name.clone(),
        });
    }

    let params = transformation
        .params
        .as_ref()
        .ok_or(SteelRequestMappingError::MissingParams {
            missing_key: PARAM_SCRIPT,
        })?;

    let script = required_param(params, PARAM_SCRIPT)?.to_owned();
    let inputs = parse_json_param::<BTreeMap<String, SteelValue>>(params, PARAM_INPUTS_JSON)?;
    let output = parse_json_param::<SteelOutputContract>(params, PARAM_OUTPUT_CONTRACT_JSON)?;
    let options = parse_eval_options(params)?;
    let request = SteelEvalRequest {
        script,
        inputs,
        output,
        options,
    };
    let id = params
        .get(PARAM_ID)
        .filter(|value| !value.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| durable_fallback_id(transformation));
    let spec = SteelTransformationSpec::new(id, request);
    spec.validate()?;

    Ok(spec)
}

/// Prepare enabled Steel scripted transformations without executing Steel.
///
/// This deterministic conversion port maps durable specs to validated boundary
/// requests and cache/provenance identity facts. It does not call the evaluator.
pub fn prepare_enabled_steel_transformations(
    pipeline: &PipelineSpec,
    policy_fingerprint: &str,
) -> Result<Vec<PreparedSteelTransformation>, SteelRuntimeExecutionError> {
    let mut prepared = Vec::new();

    for node in &pipeline.pipeline {
        for transformation in &node.transformations {
            if !transformation.enabled
                || !is_steel_durable_transformation_type(&transformation.type_name)
            {
                continue;
            }

            let spec =
                steel_transformation_from_durable_spec(transformation).map_err(|source| {
                    SteelRuntimeExecutionError::Mapping {
                        node_id: node.id.to_string(),
                        transformation_order: transformation.order,
                        source,
                    }
                })?;
            let identity =
                steel_identity_for_spec(&node.id, transformation.order, &spec, policy_fingerprint);
            let transformation_id = spec.id.clone();
            let output_contract = spec.request.output.clone();
            prepared.push(PreparedSteelTransformation {
                node_id: node.id.to_string(),
                transformation_id,
                transformation_order: transformation.order,
                identity,
                request: spec.request,
                output_contract,
            });
        }
    }

    Ok(prepared)
}

/// Evaluate prepared Steel transformations through the adapter-owned shell.
///
/// This runtime seam deliberately calls only the `seaglass-steel` boundary API
/// and returns boundary values/diagnostics without importing `steel-core` here.
pub fn evaluate_prepared_steel_transformations(
    prepared: &[PreparedSteelTransformation],
) -> Result<Vec<EvaluatedSteelTransformation>, SteelRuntimeExecutionError> {
    let mut results = Vec::new();

    for transformation in prepared {
        let result = evaluate_request(&transformation.request).map_err(|source| {
            SteelRuntimeExecutionError::Evaluation {
                node_id: transformation.node_id.clone(),
                transformation_id: transformation.transformation_id.clone(),
                transformation_order: transformation.transformation_order,
                source,
            }
        })?;

        results.push(EvaluatedSteelTransformation {
            node_id: transformation.node_id.clone(),
            transformation_id: transformation.transformation_id.clone(),
            transformation_order: transformation.transformation_order,
            identity: transformation.identity.clone(),
            output_contract: transformation.output_contract.clone(),
            result,
        });
    }

    Ok(results)
}

/// Evaluate every enabled Steel scripted transformation in a durable pipeline.
pub fn evaluate_enabled_steel_transformations(
    pipeline: &PipelineSpec,
    policy_fingerprint: &str,
) -> Result<Vec<EvaluatedSteelTransformation>, SteelRuntimeExecutionError> {
    let prepared = prepare_enabled_steel_transformations(pipeline, policy_fingerprint)?;
    evaluate_prepared_steel_transformations(&prepared)
}

/// Materialize the last enabled Steel transformation result as a runtime output table.
///
/// This preserves deterministic durable traversal: when multiple enabled Steel
/// transformations are present, the last evaluated transformation becomes the
/// runtime output for this bounded materialization slice while metadata can
/// still record all enabled transformation identities.
pub fn materialize_last_enabled_steel_result(
    evaluations: &[EvaluatedSteelTransformation],
) -> Result<Option<RuntimeTable>, SteelRuntimeExecutionError> {
    evaluations
        .last()
        .map(materialize_steel_evaluation)
        .transpose()
}

/// Convert one evaluated Steel boundary result into a backend-neutral runtime table.
pub fn materialize_steel_evaluation(
    evaluation: &EvaluatedSteelTransformation,
) -> Result<RuntimeTable, SteelRuntimeExecutionError> {
    materialize_steel_result(&evaluation.result.value, &evaluation.output_contract).map_err(
        |source| SteelRuntimeExecutionError::Materialization {
            node_id: evaluation.node_id.clone(),
            transformation_id: evaluation.transformation_id.clone(),
            transformation_order: evaluation.transformation_order,
            source,
        },
    )
}

fn materialize_steel_result(
    value: &SteelValue,
    contract: &SteelOutputContract,
) -> Result<RuntimeTable, SteelMaterializationError> {
    match contract {
        SteelOutputContract::Scalar(kind) => materialize_scalar_result(value, *kind),
        SteelOutputContract::Row(columns) => materialize_row_result(value, columns),
        SteelOutputContract::Table(columns) => materialize_table_result(value, columns),
    }
}

fn materialize_scalar_result(
    value: &SteelValue,
    kind: SteelScalarType,
) -> Result<RuntimeTable, SteelMaterializationError> {
    let runtime_value = runtime_value_for_scalar("value", value, kind)?;
    RuntimeTable::new(vec![RuntimeColumn::new("value", vec![runtime_value])?]).map_err(Into::into)
}

fn materialize_row_result(
    value: &SteelValue,
    columns: &BTreeMap<String, SteelScalarType>,
) -> Result<RuntimeTable, SteelMaterializationError> {
    let row = match value {
        SteelValue::Row(row) => row,
        other => {
            return Err(SteelMaterializationError::UnsupportedRowShape {
                actual_shape: steel_value_shape(other),
            });
        }
    };
    RuntimeTable::new(runtime_columns_from_rows(&[row], columns)?).map_err(Into::into)
}

fn materialize_table_result(
    value: &SteelValue,
    columns: &BTreeMap<String, SteelScalarType>,
) -> Result<RuntimeTable, SteelMaterializationError> {
    let rows = match value {
        SteelValue::List(rows) => rows,
        other => {
            return Err(SteelMaterializationError::UnsupportedTableShape {
                actual_shape: steel_value_shape(other),
            });
        }
    };

    let mut table_rows = Vec::with_capacity(rows.len());
    for (row_index, row) in rows.iter().enumerate() {
        match row {
            SteelValue::Row(row) => table_rows.push(row),
            other => {
                return Err(SteelMaterializationError::UnsupportedTableRowShape {
                    row_index,
                    actual_shape: steel_value_shape(other),
                });
            }
        }
    }

    RuntimeTable::new(runtime_columns_from_rows(&table_rows, columns)?).map_err(Into::into)
}

fn runtime_columns_from_rows(
    rows: &[&BTreeMap<String, SteelValue>],
    columns: &BTreeMap<String, SteelScalarType>,
) -> Result<Vec<RuntimeColumn>, SteelMaterializationError> {
    let mut runtime_columns = Vec::with_capacity(columns.len());
    for (name, kind) in columns {
        let mut values = Vec::with_capacity(rows.len());
        for row in rows {
            let value = row
                .get(name)
                .ok_or_else(|| SteelMaterializationError::MissingColumn {
                    column: name.clone(),
                })?;
            values.push(runtime_value_for_scalar(name, value, *kind)?);
        }
        runtime_columns.push(RuntimeColumn::new(name.clone(), values)?);
    }
    Ok(runtime_columns)
}

fn runtime_value_for_scalar(
    column: &str,
    value: &SteelValue,
    kind: SteelScalarType,
) -> Result<RuntimeValue, SteelMaterializationError> {
    let runtime_value = match (kind, value) {
        (SteelScalarType::Boolean, SteelValue::Boolean(value)) => RuntimeValue::Boolean(*value),
        (SteelScalarType::Integer, SteelValue::Integer(value)) => RuntimeValue::Integer(*value),
        (SteelScalarType::Float, SteelValue::Float(value)) => RuntimeValue::Float(*value),
        (SteelScalarType::String, SteelValue::String(value)) => RuntimeValue::Text(value.clone()),
        (SteelScalarType::Null, SteelValue::Null) => RuntimeValue::Null,
        (_, SteelValue::List(_)) | (_, SteelValue::Row(_)) => {
            return Err(SteelMaterializationError::UnsupportedScalarShape {
                actual_shape: steel_value_shape(value),
            });
        }
        _ => {
            return Err(SteelMaterializationError::TypeMismatch {
                column: column.to_owned(),
                expected_type: steel_scalar_type_name(kind),
                actual_shape: steel_value_shape(value),
            });
        }
    };
    Ok(runtime_value)
}

fn steel_scalar_type_name(kind: SteelScalarType) -> &'static str {
    match kind {
        SteelScalarType::Boolean => "boolean",
        SteelScalarType::Integer => "integer",
        SteelScalarType::Float => "float",
        SteelScalarType::String => "string",
        SteelScalarType::Null => "null",
    }
}

fn steel_value_shape(value: &SteelValue) -> &'static str {
    match value {
        SteelValue::Boolean(_) => "boolean",
        SteelValue::Integer(_) => "integer",
        SteelValue::Float(_) => "float",
        SteelValue::String(_) => "string",
        SteelValue::Null => "null",
        SteelValue::List(_) => "list",
        SteelValue::Row(_) => "row",
    }
}

/// Build cache/provenance identities for enabled Steel transformations without executing them.
pub fn enabled_steel_transformation_identities(
    pipeline: &PipelineSpec,
    policy_fingerprint: &str,
) -> Result<Vec<RuntimeSteelTransformationIdentity>, SteelRuntimeExecutionError> {
    let prepared = prepare_enabled_steel_transformations(pipeline, policy_fingerprint)?;
    Ok(prepared
        .into_iter()
        .map(|transformation| transformation.identity)
        .collect())
}

fn steel_identity_for_spec(
    node_id: &str,
    transformation_order: u32,
    spec: &SteelTransformationSpec,
    policy_fingerprint: &str,
) -> RuntimeSteelTransformationIdentity {
    let declared_schemas = RuntimeSteelDeclaredSchemaIdentity {
        input_schema_fingerprint: fingerprint_bytes(
            "steel-input-schema-v1",
            canonical_input_schema(&spec.request.inputs).as_bytes(),
        ),
        input_schema: canonical_input_schema(&spec.request.inputs),
        output_schema_fingerprint: fingerprint_bytes(
            "steel-output-schema-v1",
            canonical_output_schema(&spec.request.output).as_bytes(),
        ),
        output_schema: canonical_output_schema(&spec.request.output),
    };
    let script_fingerprint = spec.request.fingerprint();
    let evaluator_version = STEEL_EVALUATOR_VERSION.to_owned();
    let prelude_version = spec.request.options.prelude_version.clone();
    let cache_identity_fingerprint = steel_cache_identity_fingerprint(
        &script_fingerprint,
        &declared_schemas,
        &evaluator_version,
        &prelude_version,
        policy_fingerprint,
    );

    RuntimeSteelTransformationIdentity {
        node_id: node_id.to_owned(),
        transformation_id: spec.id.clone(),
        transformation_order,
        script_fingerprint,
        declared_schemas,
        evaluator_version,
        prelude_version,
        policy_fingerprint: policy_fingerprint.to_owned(),
        cache_identity_fingerprint,
    }
}

fn durable_fallback_id(transformation: &TransformationSpec) -> String {
    format!(
        "{}_{}_{}",
        transformation.type_name, transformation.column, transformation.order
    )
}

fn steel_cache_identity_fingerprint(
    script_fingerprint: &str,
    declared_schemas: &RuntimeSteelDeclaredSchemaIdentity,
    evaluator_version: &str,
    prelude_version: &str,
    policy_fingerprint: &str,
) -> String {
    let mut canonical = String::new();
    canonical.push_str("script=");
    canonical.push_str(script_fingerprint);
    canonical.push_str("\ninput_schema=");
    canonical.push_str(&declared_schemas.input_schema_fingerprint);
    canonical.push_str("\noutput_schema=");
    canonical.push_str(&declared_schemas.output_schema_fingerprint);
    canonical.push_str("\nevaluator=");
    canonical.push_str(evaluator_version);
    canonical.push_str("\nprelude=");
    canonical.push_str(prelude_version);
    canonical.push_str("\npolicy=");
    canonical.push_str(policy_fingerprint);
    fingerprint_bytes("steel-runtime-cache-identity-v1", canonical.as_bytes())
}

fn fingerprint_bytes(namespace: &str, bytes: &[u8]) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(namespace.as_bytes());
    hasher.update(&[0]);
    hasher.update(bytes);
    hasher.finalize().to_hex().to_string()
}

fn canonical_input_schema(inputs: &BTreeMap<String, SteelValue>) -> String {
    let mut parts = Vec::with_capacity(inputs.len());
    for (name, value) in inputs {
        parts.push(format!("{name}:{}", canonical_value_schema(value)));
    }
    format!("inputs{{{}}}", parts.join(","))
}

fn canonical_value_schema(value: &SteelValue) -> String {
    match value {
        SteelValue::Boolean(_) => "boolean".to_string(),
        SteelValue::Integer(_) => "integer".to_string(),
        SteelValue::Float(_) => "float".to_string(),
        SteelValue::String(_) => "string".to_string(),
        SteelValue::Null => "null".to_string(),
        SteelValue::List(values) => {
            let mut element_schemas = values
                .iter()
                .map(canonical_value_schema)
                .collect::<Vec<_>>();
            element_schemas.sort();
            element_schemas.dedup();
            format!("list<{}>", element_schemas.join("|"))
        }
        SteelValue::Row(columns) => {
            let mut parts = Vec::with_capacity(columns.len());
            for (name, value) in columns {
                parts.push(format!("{name}:{}", canonical_value_schema(value)));
            }
            format!("row{{{}}}", parts.join(","))
        }
    }
}

fn canonical_output_schema(output: &SteelOutputContract) -> String {
    match output {
        SteelOutputContract::Scalar(kind) => format!("scalar:{}", canonical_scalar_type(*kind)),
        SteelOutputContract::Row(columns) => canonical_columns_schema("row", columns),
        SteelOutputContract::Table(columns) => canonical_columns_schema("table", columns),
    }
}

fn canonical_columns_schema(kind: &str, columns: &BTreeMap<String, SteelScalarType>) -> String {
    let mut parts = Vec::with_capacity(columns.len());
    for (name, scalar_type) in columns {
        parts.push(format!("{name}:{}", canonical_scalar_type(*scalar_type)));
    }
    format!("{kind}{{{}}}", parts.join(","))
}

fn canonical_scalar_type(kind: SteelScalarType) -> &'static str {
    match kind {
        SteelScalarType::Boolean => "boolean",
        SteelScalarType::Integer => "integer",
        SteelScalarType::Float => "float",
        SteelScalarType::String => "string",
        SteelScalarType::Null => "null",
    }
}

fn required_param<'a>(
    params: &'a BTreeMap<String, String>,
    key: &'static str,
) -> Result<&'a str, SteelRequestMappingError> {
    let value = params
        .get(key)
        .ok_or(SteelRequestMappingError::MissingParam { key })?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(SteelRequestMappingError::MissingParam { key });
    }
    Ok(trimmed)
}

fn parse_json_param<T>(
    params: &BTreeMap<String, String>,
    key: &'static str,
) -> Result<T, SteelRequestMappingError>
where
    T: serde::de::DeserializeOwned,
{
    let value = required_param(params, key)?;
    serde_json::from_str(value).map_err(|error| SteelRequestMappingError::InvalidJsonParam {
        key,
        reason: error.to_string(),
    })
}

fn parse_eval_options(
    params: &BTreeMap<String, String>,
) -> Result<SteelEvalOptions, SteelRequestMappingError> {
    let mut options = SteelEvalOptions::default();
    if let Some(prelude_version) = params
        .get(PARAM_PRELUDE_VERSION)
        .filter(|value| !value.trim().is_empty())
    {
        options.prelude_version = prelude_version.trim().to_owned();
    }
    options.max_script_bytes =
        parse_optional_u32(params, PARAM_MAX_SCRIPT_BYTES, options.max_script_bytes)?;
    options.max_input_rows =
        parse_optional_u32(params, PARAM_MAX_INPUT_ROWS, options.max_input_rows)?;
    options.max_output_rows =
        parse_optional_u32(params, PARAM_MAX_OUTPUT_ROWS, options.max_output_rows)?;
    options.max_value_depth =
        parse_optional_u16(params, PARAM_MAX_VALUE_DEPTH, options.max_value_depth)?;
    Ok(options)
}

fn parse_optional_u32(
    params: &BTreeMap<String, String>,
    key: &'static str,
    default: u32,
) -> Result<u32, SteelRequestMappingError> {
    match params
        .get(key)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
    {
        Some(value) => value
            .parse::<u32>()
            .ok()
            .filter(|parsed| *parsed > 0)
            .ok_or_else(|| SteelRequestMappingError::InvalidIntegerParam {
                key,
                value: value.to_owned(),
            }),
        None => Ok(default),
    }
}

fn parse_optional_u16(
    params: &BTreeMap<String, String>,
    key: &'static str,
    default: u16,
) -> Result<u16, SteelRequestMappingError> {
    match params
        .get(key)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
    {
        Some(value) => value
            .parse::<u16>()
            .ok()
            .filter(|parsed| *parsed > 0)
            .ok_or_else(|| SteelRequestMappingError::InvalidIntegerParam {
                key,
                value: value.to_owned(),
            }),
        None => Ok(default),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_kernel::pipeline::{NodeSpec, PipelineSpec};
    use seaglass_steel::request_owner::DEFAULT_PRELUDE_VERSION;
    use seaglass_steel::value_owner::{
        SteelDiagnosticKind, SteelEvalMetadata, SteelOutputContract, SteelScalarType, SteelValue,
    };

    const SAMPLE_NODE_ID: &str = "node-1";
    const SAMPLE_POLICY_FINGERPRINT: &str = "policy-a";
    const SAMPLE_TRANSFORMATION_ID: &str = "node_1_transform_1";
    const SAMPLE_TRANSFORMATION_ORDER: u32 = 2;
    const SAMPLE_MAX_SCRIPT_BYTES: &str = "1024";
    const SAMPLE_MAX_VALUE_DEPTH: &str = "16";
    const INVALID_ZERO_BUDGET: &str = "0";

    #[test]
    fn maps_durable_params_to_validated_steel_request() {
        let transformation = steel_transformation(sample_params());

        let spec = steel_transformation_from_durable_spec(&transformation)
            .expect("durable Steel transformation should map to boundary request");

        assert_eq!(spec.id, "node_1_transform_1");
        assert_eq!(spec.request.script, "(+ amount 1)");
        assert_eq!(
            spec.request.inputs.get("amount"),
            Some(&SteelValue::Integer(41))
        );
        assert_eq!(
            spec.request.output,
            SteelOutputContract::Scalar(SteelScalarType::Integer)
        );
        assert_eq!(spec.request.options.max_script_bytes, 1024);
        assert_eq!(spec.request.options.max_value_depth, 16);
        spec.validate().expect("mapped request should validate");
    }

    #[test]
    fn missing_script_is_structured_mapping_error() {
        let mut params = sample_params();
        params.remove(PARAM_SCRIPT);
        let transformation = steel_transformation(params);

        let error = steel_transformation_from_durable_spec(&transformation)
            .expect_err("missing script should be rejected");

        assert!(matches!(
            error,
            SteelRequestMappingError::MissingParam { key: PARAM_SCRIPT }
        ));
    }

    #[test]
    fn invalid_output_contract_json_is_structured_mapping_error() {
        let mut params = sample_params();
        params.insert(PARAM_OUTPUT_CONTRACT_JSON.to_owned(), "not-json".to_owned());
        let transformation = steel_transformation(params);

        let error = steel_transformation_from_durable_spec(&transformation)
            .expect_err("invalid output contract should be rejected");

        assert!(matches!(
            error,
            SteelRequestMappingError::InvalidJsonParam {
                key: PARAM_OUTPUT_CONTRACT_JSON,
                ..
            }
        ));
    }

    #[test]
    fn unsupported_materialization_shape_fails_closed() {
        let identity =
            enabled_steel_transformation_identities(&steel_pipeline(sample_params()), "policy-a")
                .expect("identity fixture should map")
                .remove(0);
        let evaluation = EvaluatedSteelTransformation {
            node_id: "node-1".to_owned(),
            transformation_id: "bad-row-shape".to_owned(),
            transformation_order: 2,
            identity,
            output_contract: SteelOutputContract::Row(BTreeMap::from([(
                "answer".to_owned(),
                SteelScalarType::Integer,
            )])),
            result: SteelEvalResult {
                value: SteelValue::String("not-a-row".to_owned()),
                metadata: SteelEvalMetadata {
                    script_fingerprint: "test-script".to_owned(),
                    evaluator_version: STEEL_EVALUATOR_VERSION.to_owned(),
                    prelude_version: "seaglass-steel-prelude-v1".to_owned(),
                    diagnostics: Vec::new(),
                },
            },
        };

        let error = materialize_steel_evaluation(&evaluation)
            .expect_err("non-row result must fail closed during materialization");

        assert!(matches!(
            error,
            SteelRuntimeExecutionError::Materialization {
                source: SteelMaterializationError::UnsupportedRowShape {
                    actual_shape: "string"
                },
                ..
            }
        ));
    }

    #[test]
    fn forbidden_capability_is_rejected_by_boundary_validation() {
        let mut params = sample_params();
        params.insert(
            PARAM_SCRIPT.to_owned(),
            "(open-input-file \"secret\")".to_owned(),
        );
        let transformation = steel_transformation(params);

        let error = steel_transformation_from_durable_spec(&transformation)
            .expect_err("forbidden host capability should be rejected");

        assert!(matches!(
            error,
            SteelRequestMappingError::Boundary {
                source: SteelBoundaryError::Diagnostic(diagnostic),
            } if diagnostic.kind == SteelDiagnosticKind::ForbiddenCapability
        ));
    }

    #[test]
    fn unsupported_type_is_not_mapped_as_steel() {
        let transformation = TransformationSpec {
            type_name: "Uppercase".to_owned(),
            params: Some(sample_params()),
            ..steel_transformation(BTreeMap::new())
        };

        let error = steel_transformation_from_durable_spec(&transformation)
            .expect_err("non-Steel transformations should not map");

        assert!(matches!(
            error,
            SteelRequestMappingError::UnsupportedTransformationType { .. }
        ));
    }

    #[test]
    fn prepares_enabled_runtime_path_without_executing_steel() {
        let pipeline = steel_pipeline(sample_params());

        let prepared = prepare_enabled_steel_transformations(&pipeline, SAMPLE_POLICY_FINGERPRINT)
            .expect("valid Steel transformation should prepare without evaluation");

        assert_eq!(prepared.len(), 1);
        let transformation = &prepared[0];
        assert_eq!(transformation.node_id, SAMPLE_NODE_ID);
        assert_eq!(transformation.transformation_id, SAMPLE_TRANSFORMATION_ID);
        assert_eq!(
            transformation.transformation_order,
            SAMPLE_TRANSFORMATION_ORDER
        );
        assert_eq!(transformation.request.script, "(+ amount 1)");
        assert_eq!(
            transformation.output_contract,
            SteelOutputContract::Scalar(SteelScalarType::Integer)
        );
        assert_eq!(
            transformation.identity.transformation_id,
            transformation.transformation_id
        );
    }

    #[test]
    fn prepare_enabled_runtime_path_rejects_invalid_budget_without_execution() {
        let mut params = sample_params();
        params.insert(
            PARAM_MAX_SCRIPT_BYTES.to_owned(),
            INVALID_ZERO_BUDGET.to_owned(),
        );
        let pipeline = steel_pipeline(params);

        let error = prepare_enabled_steel_transformations(&pipeline, SAMPLE_POLICY_FINGERPRINT)
            .expect_err("invalid budget should fail before Steel evaluation");

        assert!(matches!(
            error,
            SteelRuntimeExecutionError::Mapping {
                source: SteelRequestMappingError::InvalidIntegerParam {
                    key: PARAM_MAX_SCRIPT_BYTES,
                    value,
                },
                ..
            } if value == INVALID_ZERO_BUDGET
        ));
    }

    #[cfg(not(feature = "steel-engine"))]
    #[test]
    fn evaluates_enabled_runtime_path_through_steel_boundary() {
        let pipeline = steel_pipeline(sample_params());

        let error = evaluate_enabled_steel_transformations(&pipeline, "policy-a")
            .expect_err("default build should reach seaglass-steel unsupported engine diagnostic");

        match error {
            SteelRuntimeExecutionError::Evaluation {
                node_id,
                transformation_id,
                transformation_order,
                source,
            } => {
                assert_eq!(node_id, "node-1");
                assert_eq!(transformation_id, "node_1_transform_1");
                assert_eq!(transformation_order, 2);
                assert!(matches!(
                    source,
                    SteelBoundaryError::Diagnostic(diagnostic)
                        if diagnostic.kind == SteelDiagnosticKind::UnsupportedPolicy
                ));
            }
            other => panic!("expected Steel boundary evaluation error, got {other:?}"),
        }
    }

    #[test]
    fn runtime_path_surfaces_mapping_diagnostics_before_evaluation() {
        let mut params = sample_params();
        params.remove(PARAM_OUTPUT_CONTRACT_JSON);
        let pipeline = steel_pipeline(params);

        let error = evaluate_enabled_steel_transformations(&pipeline, "policy-a")
            .expect_err("invalid durable params should fail during mapping");

        assert!(matches!(
            error,
            SteelRuntimeExecutionError::Mapping {
                source: SteelRequestMappingError::MissingParam {
                    key: PARAM_OUTPUT_CONTRACT_JSON
                },
                ..
            }
        ));
    }

    #[test]
    fn runtime_path_skips_disabled_steel_transformations() {
        let mut transformation = steel_transformation(sample_params());
        transformation.enabled = false;
        let mut node = NodeSpec::new(
            ("node-1").try_into().expect("valid fixture ID"),
            "steel node",
        );
        node.transformations.push(transformation);
        let pipeline = PipelineSpec {
            pipeline: vec![node],
            ..PipelineSpec::default()
        };

        let results = evaluate_enabled_steel_transformations(&pipeline, "policy-a")
            .expect("disabled Steel transformation should be skipped");

        assert!(results.is_empty());
    }

    #[cfg(feature = "steel-engine")]
    #[test]
    fn enabled_runtime_path_evaluates_scalar_transformation() {
        let pipeline = steel_pipeline(sample_params());

        let results = evaluate_enabled_steel_transformations(&pipeline, "policy-a")
            .expect("enabled scalar Steel transformation should evaluate");

        assert_eq!(results.len(), 1);
        let result = &results[0];
        assert_eq!(result.node_id, "node-1");
        assert_eq!(result.transformation_id, "node_1_transform_1");
        assert_eq!(result.transformation_order, 2);
        assert_eq!(result.result.value, SteelValue::Integer(42));
        assert_eq!(
            result.result.metadata.script_fingerprint,
            result.identity.script_fingerprint
        );
        assert_eq!(
            result.identity.declared_schemas.input_schema,
            "inputs{amount:integer}"
        );
        assert_eq!(
            result.identity.declared_schemas.output_schema,
            "scalar:integer"
        );
        let table = materialize_steel_evaluation(result).expect("scalar result should materialize");
        assert_eq!(table.column_names(), vec!["value"]);
        assert_eq!(table.column_display_values("value").unwrap(), vec!["42"]);
    }

    #[cfg(feature = "steel-engine")]
    #[test]
    fn enabled_runtime_path_evaluates_row_transformation() {
        let pipeline = steel_pipeline(params_for(
            "node_1_row_transform",
            r#"(list (+ amount 1) "ok")"#,
            r#"{"amount":{"Integer":41}}"#,
            r#"{"Row":{"answer":"Integer","label":"String"}}"#,
        ));

        let results = evaluate_enabled_steel_transformations(&pipeline, "policy-a")
            .expect("enabled row Steel transformation should evaluate");

        let row = BTreeMap::from([
            ("answer".to_owned(), SteelValue::Integer(42)),
            ("label".to_owned(), SteelValue::String("ok".to_owned())),
        ]);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].result.value, SteelValue::Row(row));
        assert_eq!(
            results[0].identity.declared_schemas.output_schema,
            "row{answer:integer,label:string}"
        );
        let table =
            materialize_steel_evaluation(&results[0]).expect("row result should materialize");
        assert_eq!(table.column_names(), vec!["answer", "label"]);
        assert_eq!(table.column_display_values("answer").unwrap(), vec!["42"]);
        assert_eq!(table.column_display_values("label").unwrap(), vec!["ok"]);
    }

    #[cfg(feature = "steel-engine")]
    #[test]
    fn enabled_runtime_path_evaluates_table_transformation() {
        let pipeline = steel_pipeline(params_for(
            "node_1_table_transform",
            r#"(list (list 1 "a") (list 2 "b"))"#,
            r#"{}"#,
            r#"{"Table":{"id":"Integer","label":"String"}}"#,
        ));

        let results = evaluate_enabled_steel_transformations(&pipeline, "policy-a")
            .expect("enabled table Steel transformation should evaluate");

        let table = SteelValue::List(vec![
            SteelValue::Row(BTreeMap::from([
                ("id".to_owned(), SteelValue::Integer(1)),
                ("label".to_owned(), SteelValue::String("a".to_owned())),
            ])),
            SteelValue::Row(BTreeMap::from([
                ("id".to_owned(), SteelValue::Integer(2)),
                ("label".to_owned(), SteelValue::String("b".to_owned())),
            ])),
        ]);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].result.value, table);
        assert_eq!(
            results[0].identity.declared_schemas.output_schema,
            "table{id:integer,label:string}"
        );
        let runtime_table =
            materialize_steel_evaluation(&results[0]).expect("table result should materialize");
        assert_eq!(runtime_table.column_names(), vec!["id", "label"]);
        assert_eq!(
            runtime_table.column_display_values("id").unwrap(),
            vec!["1", "2"]
        );
        assert_eq!(
            runtime_table.column_display_values("label").unwrap(),
            vec!["a", "b"]
        );
    }

    #[cfg(feature = "steel-engine")]
    #[test]
    fn enabled_runtime_path_surfaces_type_mismatch_diagnostic() {
        let pipeline = steel_pipeline(params_for(
            "node_1_type_mismatch_transform",
            r#""not an integer""#,
            r#"{}"#,
            r#"{"Scalar":"Integer"}"#,
        ));

        let error = evaluate_enabled_steel_transformations(&pipeline, "policy-a")
            .expect_err("type mismatch should fail through seaglass-steel boundary");

        assert_runtime_diagnostic_kind(error, SteelDiagnosticKind::Type);
    }

    #[cfg(feature = "steel-engine")]
    #[test]
    fn enabled_runtime_path_surfaces_budget_exhaustion_diagnostic() {
        let mut params = params_for(
            "node_1_budget_transform",
            r#"(list (list 1) (list 2))"#,
            r#"{}"#,
            r#"{"Table":{"id":"Integer"}}"#,
        );
        params.insert(PARAM_MAX_OUTPUT_ROWS.to_owned(), "1".to_owned());
        let pipeline = steel_pipeline(params);

        let error = evaluate_enabled_steel_transformations(&pipeline, "policy-a")
            .expect_err("output budget exhaustion should fail through seaglass-steel boundary");

        assert_runtime_diagnostic_kind(error, SteelDiagnosticKind::Budget);
    }

    #[test]
    fn steel_identity_records_cache_provenance_fields() {
        let pipeline = steel_pipeline(sample_params());

        let identities = enabled_steel_transformation_identities(&pipeline, "policy-a")
            .expect("valid Steel mapping should produce identity");

        assert_eq!(identities.len(), 1);
        let identity = &identities[0];
        assert_eq!(identity.node_id, "node-1");
        assert_eq!(identity.transformation_id, "node_1_transform_1");
        assert_eq!(identity.transformation_order, 2);
        assert_eq!(identity.policy_fingerprint, "policy-a");
        assert_eq!(identity.evaluator_version, STEEL_EVALUATOR_VERSION);
        assert_eq!(identity.prelude_version, DEFAULT_PRELUDE_VERSION);
        assert_eq!(
            identity.declared_schemas.input_schema,
            "inputs{amount:integer}"
        );
        assert_eq!(identity.declared_schemas.output_schema, "scalar:integer");
        assert!(!identity.script_fingerprint.is_empty());
        assert!(!identity
            .declared_schemas
            .input_schema_fingerprint
            .is_empty());
        assert!(!identity
            .declared_schemas
            .output_schema_fingerprint
            .is_empty());
        assert!(!identity.cache_identity_fingerprint.is_empty());
    }

    #[test]
    fn steel_cache_identity_changes_with_policy_and_declared_schema() {
        let pipeline = steel_pipeline(sample_params());
        let policy_a = enabled_steel_transformation_identities(&pipeline, "policy-a")
            .expect("policy-a identity should map")
            .remove(0);
        let policy_b = enabled_steel_transformation_identities(&pipeline, "policy-b")
            .expect("policy-b identity should map")
            .remove(0);

        let mut params = sample_params();
        params.insert(
            PARAM_OUTPUT_CONTRACT_JSON.to_owned(),
            r#"{"Scalar":"String"}"#.to_owned(),
        );
        let schema_changed =
            enabled_steel_transformation_identities(&steel_pipeline(params), "policy-a")
                .expect("schema-changed identity should map")
                .remove(0);

        assert_ne!(
            policy_a.cache_identity_fingerprint,
            policy_b.cache_identity_fingerprint
        );
        assert_ne!(
            policy_a.cache_identity_fingerprint,
            schema_changed.cache_identity_fingerprint
        );
        assert_ne!(
            policy_a.declared_schemas.output_schema_fingerprint,
            schema_changed.declared_schemas.output_schema_fingerprint
        );
    }

    #[test]
    fn steel_cache_identity_changes_with_script_and_input_schema() {
        let baseline =
            enabled_steel_transformation_identities(&steel_pipeline(sample_params()), "policy-a")
                .expect("baseline identity should map")
                .remove(0);

        let script_changed = enabled_steel_transformation_identities(
            &steel_pipeline(params_for(
                "node_1_transform_1",
                "(+ amount 2)",
                r#"{"amount":{"Integer":41}}"#,
                r#"{"Scalar":"Integer"}"#,
            )),
            "policy-a",
        )
        .expect("script-changed identity should map")
        .remove(0);

        let input_schema_changed = enabled_steel_transformation_identities(
            &steel_pipeline(params_for(
                "node_1_transform_1",
                "(+ amount 1)",
                r#"{"amount":{"Float":41.0}}"#,
                r#"{"Scalar":"Integer"}"#,
            )),
            "policy-a",
        )
        .expect("input-schema-changed identity should map")
        .remove(0);

        assert_ne!(
            baseline.script_fingerprint,
            script_changed.script_fingerprint
        );
        assert_ne!(
            baseline.cache_identity_fingerprint,
            script_changed.cache_identity_fingerprint
        );
        assert_ne!(
            baseline.declared_schemas.input_schema_fingerprint,
            input_schema_changed
                .declared_schemas
                .input_schema_fingerprint
        );
        assert_ne!(
            baseline.cache_identity_fingerprint,
            input_schema_changed.cache_identity_fingerprint
        );
    }

    #[cfg(feature = "steel-engine")]
    fn assert_runtime_diagnostic_kind(
        error: SteelRuntimeExecutionError,
        expected: SteelDiagnosticKind,
    ) {
        match error {
            SteelRuntimeExecutionError::Evaluation {
                source: SteelBoundaryError::Diagnostic(diagnostic),
                ..
            } => assert_eq!(diagnostic.kind, expected),
            other => panic!("expected Steel boundary diagnostic {expected:?}, got {other:?}"),
        }
    }

    fn steel_pipeline(params: BTreeMap<String, String>) -> PipelineSpec {
        let mut node = NodeSpec::new(
            (SAMPLE_NODE_ID).try_into().expect("valid fixture ID"),
            "steel node",
        );
        node.transformations.push(steel_transformation(params));
        PipelineSpec {
            pipeline: vec![node],
            ..PipelineSpec::default()
        }
    }

    fn steel_transformation(params: BTreeMap<String, String>) -> TransformationSpec {
        TransformationSpec {
            type_name: "SteelLisp".to_owned(),
            column: "amount".to_owned(),
            description: "bounded Steel scripted transformation".to_owned(),
            enabled: true,
            params: Some(params),
            where_clause: None,
            validate: None,
            output_mode: Default::default(),
            order: SAMPLE_TRANSFORMATION_ORDER,
        }
    }

    fn sample_params() -> BTreeMap<String, String> {
        params_for(
            SAMPLE_TRANSFORMATION_ID,
            "(+ amount 1)",
            r#"{"amount":{"Integer":41}}"#,
            r#"{"Scalar":"Integer"}"#,
        )
    }

    fn params_for(
        id: &str,
        script: &str,
        inputs_json: &str,
        output_contract_json: &str,
    ) -> BTreeMap<String, String> {
        BTreeMap::from([
            (PARAM_ID.to_owned(), id.to_owned()),
            (PARAM_SCRIPT.to_owned(), script.to_owned()),
            (PARAM_INPUTS_JSON.to_owned(), inputs_json.to_owned()),
            (
                PARAM_OUTPUT_CONTRACT_JSON.to_owned(),
                output_contract_json.to_owned(),
            ),
            (
                PARAM_MAX_SCRIPT_BYTES.to_owned(),
                SAMPLE_MAX_SCRIPT_BYTES.to_owned(),
            ),
            (
                PARAM_MAX_VALUE_DEPTH.to_owned(),
                SAMPLE_MAX_VALUE_DEPTH.to_owned(),
            ),
        ])
    }
}
