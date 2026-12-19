//! Wire envelopes, framing helpers, base64 codec, and schema/payload validators
//! for the `seaglass.process-port.v1` protocol.

use std::collections::BTreeMap;

use crate::types::{
    AbiDataType, AbiError, AbiErrorCode, AbiLimits, AbiParameterMap, AbiProvenanceEdge,
    DataPlaneFormat, DataPlanePayload, ExecutionReceipt, OperationName, PluginManifest,
    ProviderCapability, ProviderName, SharedSinkPolicyFacts, TableSchema, TableSchemaRef,
};

/// Wire protocol version for out-of-process provider ports.
pub const PROCESS_PORT_PROTOCOL_VERSION: &str = "seaglass.process-port.v1";

/// Host configuration file schema for authorizing an out-of-process provider port.
pub const PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION: &str = "seaglass.process-port-host.v1";

/// Domain separator prefix for rolling BLAKE3 stream digests.
pub const PROCESS_PORT_STREAM_HASH_DOMAIN: &str = "seaglass.process-port.stream.v1";

/// Default byte threshold above which outbound payloads use `0600` file handoff.
pub const DEFAULT_PROCESS_PORT_INLINE_PAYLOAD_THRESHOLD_BYTES: u64 = 4 * 1024 * 1024;

/// Maximum number of cell/column provenance edges permitted on a single execution receipt.
pub const MAX_PROVENANCE_EDGES: usize = 1024;

/// Execution lifecycle mode for an out-of-process provider port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessPortSessionMode {
    #[default]
    SingleShot,
    PersistentNdjson,
}

/// Host-enforced OS confinement policy for an out-of-process provider port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessPortSandboxPolicy {
    #[default]
    None,
    ReadOnlyHandoff,
}

/// Out-of-band data-plane handoff transport between host and process port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessPortHandoffTransport {
    #[default]
    #[serde(rename = "file_0600")]
    File0600,
    MemfdSealed,
}

/// Host-supplied configuration for spawning one bounded out-of-process provider port.
///
/// Durable pipeline specs never supply this configuration; it is owned solely by the host.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProcessPortHostConfig {
    pub schema_version: String,
    pub executable: String,
    #[serde(default = "default_empty_vec")]
    pub args: Vec<String>,
    pub timeout_ms: u64,
    pub max_response_bytes: u64,
    pub max_rows: u64,
    pub max_payload_bytes: u64,
    pub allowed_capabilities: Vec<ProviderCapability>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub handoff_dir: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub inline_payload_threshold_bytes: Option<u64>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub session_mode: Option<ProcessPortSessionMode>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub sandbox: Option<ProcessPortSandboxPolicy>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub preferred_format: Option<DataPlaneFormat>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub handoff_transport: Option<ProcessPortHandoffTransport>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub executable_blake3: Option<String>,
}

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

impl ProcessPortHostConfig {
    /// Effective byte threshold above which outbound payloads use `0600` file handoff.
    pub fn effective_inline_payload_threshold_bytes(&self) -> u64 {
        self.inline_payload_threshold_bytes
            .unwrap_or(DEFAULT_PROCESS_PORT_INLINE_PAYLOAD_THRESHOLD_BYTES)
    }

    /// Effective session lifecycle mode (defaults to `SingleShot` when omitted).
    pub fn effective_session_mode(&self) -> ProcessPortSessionMode {
        self.session_mode
            .unwrap_or(ProcessPortSessionMode::SingleShot)
    }

    /// Effective OS confinement policy (defaults to `None` when omitted).
    pub fn effective_sandbox(&self) -> ProcessPortSandboxPolicy {
        self.sandbox.unwrap_or(ProcessPortSandboxPolicy::None)
    }

    /// Effective data-plane format preference (defaults to `Parquet` for v1 compatibility).
    pub fn effective_preferred_format(&self) -> DataPlaneFormat {
        self.preferred_format.unwrap_or(DataPlaneFormat::Parquet)
    }

    /// Effective out-of-band handoff transport (defaults to `File0600` for v1 compatibility).
    pub fn effective_handoff_transport(&self) -> ProcessPortHandoffTransport {
        self.handoff_transport
            .unwrap_or(ProcessPortHandoffTransport::File0600)
    }
}

/// Wire-encoded bounded data-plane payload with canonical base64 bytes or out-of-band handoff.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProcessPortPayload {
    pub format: DataPlaneFormat,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub bytes_base64: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub artifact_ref: Option<String>,
    pub row_count: Option<u64>,
    pub byte_count: u64,
    pub schema_hash: String,
    pub data_hash: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub batch_index: Option<u64>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub is_final: Option<bool>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub handoff_transport: Option<ProcessPortHandoffTransport>,
}

/// Control/data request sent on stdin to an out-of-process provider port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ProcessPortRequest {
    Manifest {
        protocol_version: String,
    },
    PlanSink {
        protocol_version: String,
        provider: ProviderName,
        endpoint: OperationName,
        params: AbiParameterMap,
        max_rows: u64,
        max_bytes: u64,
    },
    InvokeSink {
        protocol_version: String,
        provider: ProviderName,
        endpoint: OperationName,
        params: AbiParameterMap,
        input: ProcessPortPayload,
        limits: AbiLimits,
        allowed_capabilities: Vec<ProviderCapability>,
    },
    InvokeSinkBatch {
        protocol_version: String,
        provider: ProviderName,
        endpoint: OperationName,
        params: AbiParameterMap,
        input: ProcessPortPayload,
        limits: AbiLimits,
        allowed_capabilities: Vec<ProviderCapability>,
    },
    InvokeSource {
        protocol_version: String,
        provider: ProviderName,
        endpoint: OperationName,
        params: AbiParameterMap,
        limits: AbiLimits,
        allowed_capabilities: Vec<ProviderCapability>,
        #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
        projected_columns: Option<Vec<String>>,
    },
    InvokeSourceNext {
        protocol_version: String,
        provider: ProviderName,
        endpoint: OperationName,
        batch_index: u64,
        limits: AbiLimits,
    },
    InvokeTransform {
        protocol_version: String,
        provider: ProviderName,
        endpoint: OperationName,
        params: AbiParameterMap,
        input: ProcessPortPayload,
        limits: AbiLimits,
        allowed_capabilities: Vec<ProviderCapability>,
    },
    InvokeTransformBatch {
        protocol_version: String,
        provider: ProviderName,
        endpoint: OperationName,
        params: AbiParameterMap,
        input: ProcessPortPayload,
        limits: AbiLimits,
        allowed_capabilities: Vec<ProviderCapability>,
    },
}

/// Control/data response emitted on stdout by an out-of-process provider port.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProcessPortResponse {
    Manifest {
        protocol_version: String,
        manifest: PluginManifest,
    },
    PlanSink {
        protocol_version: String,
        facts: SharedSinkPolicyFacts,
    },
    InvokeSink {
        protocol_version: String,
        receipt: ExecutionReceipt,
    },
    InvokeSinkBatch {
        protocol_version: String,
        batch_index: u64,
        is_final: bool,
        rolling_data_hash: String,
        #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
        receipt: Option<ExecutionReceipt>,
    },
    InvokeSource {
        protocol_version: String,
        output: ProcessPortPayload,
        output_schema: TableSchema,
        receipt: ExecutionReceipt,
    },
    InvokeSourceNext {
        protocol_version: String,
        output: ProcessPortPayload,
        output_schema: TableSchema,
        receipt: ExecutionReceipt,
    },
    InvokeTransform {
        protocol_version: String,
        output: ProcessPortPayload,
        output_schema: TableSchema,
        receipt: ExecutionReceipt,
    },
    InvokeTransformBatch {
        protocol_version: String,
        batch_index: u64,
        is_final: bool,
        rolling_input_data_hash: String,
        rolling_output_data_hash: String,
        output: ProcessPortPayload,
        output_schema: TableSchema,
        #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
        receipt: Option<ExecutionReceipt>,
    },
    Error {
        protocol_version: String,
        code: AbiErrorCode,
        message: String,
    },
}

/// Encode a process-port request as canonical UTF-8 JSON bytes.
pub fn encode_process_port_request_json(request: &ProcessPortRequest) -> Result<Vec<u8>, AbiError> {
    serde_json::to_vec(request).map_err(|error| AbiError {
        code: AbiErrorCode::InvalidParameters,
        message: format!("failed to encode process-port request: {error}"),
        provider: None,
        operation: None,
    })
}

/// Decode a process-port request from UTF-8 JSON bytes and verify protocol version.
pub fn decode_process_port_request_json(bytes: &[u8]) -> Result<ProcessPortRequest, AbiError> {
    let request: ProcessPortRequest = serde_json::from_slice(bytes).map_err(|_| AbiError {
        code: AbiErrorCode::InvalidParameters,
        message: "malformed process-port request JSON".to_string(),
        provider: None,
        operation: None,
    })?;
    let version = match &request {
        ProcessPortRequest::Manifest { protocol_version }
        | ProcessPortRequest::PlanSink {
            protocol_version, ..
        }
        | ProcessPortRequest::InvokeSink {
            protocol_version, ..
        }
        | ProcessPortRequest::InvokeSinkBatch {
            protocol_version, ..
        }
        | ProcessPortRequest::InvokeSource {
            protocol_version, ..
        }
        | ProcessPortRequest::InvokeSourceNext {
            protocol_version, ..
        }
        | ProcessPortRequest::InvokeTransform {
            protocol_version, ..
        }
        | ProcessPortRequest::InvokeTransformBatch {
            protocol_version, ..
        } => protocol_version.as_str(),
    };
    if version != PROCESS_PORT_PROTOCOL_VERSION {
        return Err(AbiError {
            code: AbiErrorCode::InvalidParameters,
            message: "unsupported process-port request protocol_version".to_string(),
            provider: None,
            operation: None,
        });
    }
    Ok(request)
}

/// Encode a process-port response as canonical UTF-8 JSON bytes.
pub fn encode_process_port_response_json(
    response: &ProcessPortResponse,
) -> Result<Vec<u8>, AbiError> {
    serde_json::to_vec(response).map_err(|error| AbiError {
        code: AbiErrorCode::OutputValidationFailed,
        message: format!("failed to encode process-port response: {error}"),
        provider: None,
        operation: None,
    })
}

/// Decode a process-port response from bounded UTF-8 JSON bytes and verify protocol version.
pub fn decode_process_port_response_json(bytes: &[u8]) -> Result<ProcessPortResponse, AbiError> {
    let response: ProcessPortResponse = serde_json::from_slice(bytes).map_err(|_| AbiError {
        code: AbiErrorCode::OutputValidationFailed,
        message: "malformed process-port response JSON".to_string(),
        provider: None,
        operation: None,
    })?;
    let version = match &response {
        ProcessPortResponse::Manifest {
            protocol_version, ..
        }
        | ProcessPortResponse::PlanSink {
            protocol_version, ..
        }
        | ProcessPortResponse::InvokeSink {
            protocol_version, ..
        }
        | ProcessPortResponse::InvokeSinkBatch {
            protocol_version, ..
        }
        | ProcessPortResponse::InvokeSource {
            protocol_version, ..
        }
        | ProcessPortResponse::InvokeSourceNext {
            protocol_version, ..
        }
        | ProcessPortResponse::InvokeTransform {
            protocol_version, ..
        }
        | ProcessPortResponse::InvokeTransformBatch {
            protocol_version, ..
        }
        | ProcessPortResponse::Error {
            protocol_version, ..
        } => protocol_version.as_str(),
    };
    if version != PROCESS_PORT_PROTOCOL_VERSION {
        return Err(AbiError {
            code: AbiErrorCode::OutputValidationFailed,
            message: "unsupported process-port response protocol_version".to_string(),
            provider: None,
            operation: None,
        });
    }
    Ok(response)
}

/// Deterministic lowercase BLAKE3 hex digest for process-port redaction handles.
pub fn process_port_blake3_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// Stream-hash any `std::io::Read` source into a lowercase 64-character BLAKE3 hex digest.
pub fn process_port_blake3_reader<R: std::io::Read>(reader: &mut R) -> std::io::Result<String> {
    let mut hasher = blake3::Hasher::new();
    let mut buffer = [0u8; 8_192];
    loop {
        let read_len = reader.read(&mut buffer)?;
        if read_len == 0 {
            break;
        }
        hasher.update(&buffer[..read_len]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

/// Validate a host-supplied `executable_blake3` digest pin (64 lowercase hex characters).
pub fn validate_executable_blake3(digest: &str) -> Result<(), AbiError> {
    if !is_lowercase_blake3_hex(digest) {
        return Err(AbiError {
            code: AbiErrorCode::InvalidParameters,
            message: "process-port executable_blake3 must be 64 lowercase hex characters"
                .to_string(),
            provider: None,
            operation: None,
        });
    }
    Ok(())
}

/// Validate cross-boundary cell/column provenance edges against ABI bounds and path/control-char safety.
pub fn validate_provenance_edges(
    edges: &[AbiProvenanceEdge],
    limits: AbiLimits,
) -> Result<(), AbiError> {
    if edges.len() > MAX_PROVENANCE_EDGES {
        return Err(AbiError {
            code: AbiErrorCode::LimitExceeded,
            message: "provenance_edges count exceeds maximum limit".to_string(),
            provider: None,
            operation: None,
        });
    }
    for edge in edges {
        validate_provenance_token("source_column", &edge.source_column, limits.max_name_bytes)?;
        validate_provenance_token("target_column", &edge.target_column, limits.max_name_bytes)?;
        validate_provenance_token("derivation_op", &edge.derivation_op, limits.max_name_bytes)?;
        if let Some(rule_id) = edge.rule_id.as_deref() {
            validate_provenance_token("rule_id", rule_id, limits.max_name_bytes)?;
        }
    }
    Ok(())
}

fn validate_provenance_token(field: &str, value: &str, max_bytes: u32) -> Result<(), AbiError> {
    if value.is_empty() || value.trim() != value {
        return Err(AbiError {
            code: AbiErrorCode::OutputValidationFailed,
            message: format!("provenance edge {field} must be non-empty without outer whitespace"),
            provider: None,
            operation: None,
        });
    }
    if u64::try_from(value.len()).unwrap_or(u64::MAX) > u64::from(max_bytes) {
        return Err(AbiError {
            code: AbiErrorCode::LimitExceeded,
            message: format!("provenance edge {field} exceeds max_name_bytes"),
            provider: None,
            operation: None,
        });
    }
    let has_control = value.chars().any(char::is_control);
    let has_path_sep = value.contains('/') || value.contains('\\');
    let has_traversal_or_uri = value.contains("..") || value.contains("://");
    if has_control || has_path_sep || has_traversal_or_uri {
        return Err(AbiError {
            code: AbiErrorCode::OutputValidationFailed,
            message: format!("provenance edge {field} contains disallowed control or path tokens"),
            provider: None,
            operation: None,
        });
    }
    Ok(())
}

/// Advance a deterministic rolling BLAKE3 Merkle chain over sequential stream batches.
///
/// Both host and out-of-process provider ports use this exact framing:
/// - `prev_root = None` (batch 0): `BLAKE3("seaglass.process-port.stream.v1|0|" || batch_data_hash)`
/// - `prev_root = Some(prev)` (batch `k`): `BLAKE3("seaglass.process-port.stream.v1|" || prev || "|" || k || "|" || batch_data_hash)`
pub fn stream_rolling_blake3_step(
    prev_root: Option<&str>,
    batch_index: u64,
    batch_data_hash: &str,
) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(PROCESS_PORT_STREAM_HASH_DOMAIN.as_bytes());
    hasher.update(b"|");
    if let Some(prev) = prev_root {
        hasher.update(prev.as_bytes());
        hasher.update(b"|");
    }
    hasher.update(batch_index.to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(batch_data_hash.as_bytes());
    hasher.finalize().to_hex().to_string()
}

/// Deterministic lowercase BLAKE3 hex digest of a canonical JSON `TableSchema`.
pub fn table_schema_blake3_hex(schema: &TableSchema) -> Result<String, AbiError> {
    let bytes = serde_json::to_vec(schema).map_err(|error| AbiError {
        code: AbiErrorCode::InvalidSchema,
        message: format!("failed to hash table schema: {error}"),
        provider: None,
        operation: None,
    })?;
    Ok(process_port_blake3_hex(&bytes))
}

const MAX_SCHEMA_WORK_ITEMS: usize = 4096;

/// Validate structural invariants of a concrete `TableSchema` against ABI limits.
pub fn validate_table_schema(schema: &TableSchema, limits: AbiLimits) -> Result<(), AbiError> {
    let mut stack: Vec<(&[crate::types::FieldSchema], u32)> = Vec::with_capacity(16);
    stack.push((&schema.fields, 0));
    let mut visited: usize = 0;

    while let Some((fields, depth)) = stack.pop() {
        visited = visited.saturating_add(1);
        if visited > MAX_SCHEMA_WORK_ITEMS {
            return Err(AbiError {
                code: AbiErrorCode::LimitExceeded,
                message: "table schema exceeds maximum structural complexity".to_string(),
                provider: None,
                operation: None,
            });
        }
        if depth > limits.max_plan_depth {
            return Err(AbiError {
                code: AbiErrorCode::LimitExceeded,
                message: "table schema nesting exceeds max_plan_depth".to_string(),
                provider: None,
                operation: None,
            });
        }
        let mut seen = std::collections::BTreeSet::new();
        for field in fields {
            if field.name.trim().is_empty() {
                return Err(AbiError {
                    code: AbiErrorCode::InvalidSchema,
                    message: "table schema field name must be non-empty".to_string(),
                    provider: None,
                    operation: None,
                });
            }
            if u64::try_from(field.name.len()).unwrap_or(u64::MAX)
                > u64::from(limits.max_name_bytes)
            {
                return Err(AbiError {
                    code: AbiErrorCode::LimitExceeded,
                    message: "table schema field name exceeds max_name_bytes".to_string(),
                    provider: None,
                    operation: None,
                });
            }
            if seen.len() >= MAX_SCHEMA_WORK_ITEMS {
                return Err(AbiError {
                    code: AbiErrorCode::LimitExceeded,
                    message: "table schema field count exceeds limit".to_string(),
                    provider: None,
                    operation: None,
                });
            }
            if !seen.insert(field.name.as_str()) {
                return Err(AbiError {
                    code: AbiErrorCode::InvalidSchema,
                    message: format!("table schema contains duplicate column '{}'", field.name),
                    provider: None,
                    operation: None,
                });
            }
            let mut cur_ty = &field.data_type;
            let mut cur_depth = depth;
            while let AbiDataType::List(inner) = cur_ty {
                cur_depth = cur_depth.saturating_add(1);
                if cur_depth > limits.max_plan_depth {
                    return Err(AbiError {
                        code: AbiErrorCode::LimitExceeded,
                        message: "table schema nesting exceeds max_plan_depth".to_string(),
                        provider: None,
                        operation: None,
                    });
                }
                cur_ty = inner.as_ref();
            }
            if let AbiDataType::Struct(nested_fields) = cur_ty {
                if stack.len() >= MAX_SCHEMA_WORK_ITEMS {
                    return Err(AbiError {
                        code: AbiErrorCode::LimitExceeded,
                        message: "table schema exceeds maximum structural complexity".to_string(),
                        provider: None,
                        operation: None,
                    });
                }
                stack.push((nested_fields, cur_depth.saturating_add(1)));
            }
        }
    }
    Ok(())
}

/// Validate that an actual `TableSchema` satisfies a declared `TableSchemaRef`.
///
/// For `TableSchemaRef::Schema(expected)`, every declared column must exist in `actual`
/// with a matching `AbiDataType` (unless the expected type is `AbiDataType::Unknown`).
/// Additional columns in `actual` are permitted; use `validate_table_schema_exact`
/// when exact column sets and nullability must also match.
pub fn validate_table_schema_matches(
    expected: &TableSchemaRef,
    actual: &TableSchema,
) -> Result<(), AbiError> {
    let TableSchemaRef::Schema(expected_schema) = expected else {
        return Ok(());
    };
    let actual_by_name: BTreeMap<&str, &crate::types::FieldSchema> = actual
        .fields
        .iter()
        .map(|field| (field.name.as_str(), field))
        .collect();
    for required in &expected_schema.fields {
        let Some(found) = actual_by_name.get(required.name.as_str()) else {
            return Err(AbiError {
                code: AbiErrorCode::InvalidSchema,
                message: format!("missing required column '{}'", required.name),
                provider: None,
                operation: None,
            });
        };
        if !abi_data_type_compatible(&required.data_type, &found.data_type) {
            return Err(AbiError {
                code: AbiErrorCode::InvalidSchema,
                message: format!(
                    "column '{}' type mismatch: expected {:?}, got {:?}",
                    required.name, required.data_type, found.data_type
                ),
                provider: None,
                operation: None,
            });
        }
    }
    Ok(())
}

/// Strictly validate that an actual `TableSchema` matches `TableSchemaRef::Schema(expected)`
/// with no unexpected columns and compatible nullability (`expected.nullable || !actual.nullable`).
pub fn validate_table_schema_exact(
    expected: &TableSchemaRef,
    actual: &TableSchema,
) -> Result<(), AbiError> {
    let TableSchemaRef::Schema(expected_schema) = expected else {
        return Ok(());
    };
    validate_table_schema_matches(expected, actual)?;
    let expected_by_name: BTreeMap<&str, &crate::types::FieldSchema> = expected_schema
        .fields
        .iter()
        .map(|field| (field.name.as_str(), field))
        .collect();
    for field in &actual.fields {
        let Some(required) = expected_by_name.get(field.name.as_str()) else {
            return Err(AbiError {
                code: AbiErrorCode::InvalidSchema,
                message: format!("unexpected column '{}'", field.name),
                provider: None,
                operation: None,
            });
        };
        if !required.nullable && field.nullable {
            return Err(AbiError {
                code: AbiErrorCode::InvalidSchema,
                message: format!("column '{}' must not be nullable", field.name),
                provider: None,
                operation: None,
            });
        }
    }
    Ok(())
}

fn abi_data_type_compatible(expected: &AbiDataType, actual: &AbiDataType) -> bool {
    let mut stack = Vec::with_capacity(8);
    stack.push((expected, actual));
    let mut visited: usize = 0;

    while let Some((exp_ty, act_ty)) = stack.pop() {
        visited = visited.saturating_add(1);
        if visited > MAX_SCHEMA_WORK_ITEMS {
            return false;
        }
        match (exp_ty, act_ty) {
            (AbiDataType::Unknown, _) => {}
            (AbiDataType::List(exp), AbiDataType::List(act)) => {
                if stack.len() >= MAX_SCHEMA_WORK_ITEMS {
                    return false;
                }
                stack.push((exp.as_ref(), act.as_ref()));
            }
            (AbiDataType::Struct(exp_fields), AbiDataType::Struct(act_fields)) => {
                let act_map: BTreeMap<&str, &crate::types::FieldSchema> = act_fields
                    .iter()
                    .map(|field| (field.name.as_str(), field))
                    .collect();
                for exp in exp_fields {
                    let Some(act) = act_map.get(exp.name.as_str()) else {
                        return false;
                    };
                    if stack.len() >= MAX_SCHEMA_WORK_ITEMS {
                        return false;
                    }
                    stack.push((&exp.data_type, &act.data_type));
                }
            }
            _ => {
                if exp_ty != act_ty {
                    return false;
                }
            }
        }
    }
    true
}

/// Validate the wire syntax of a `ProcessPortPayload::artifact_ref` path.
pub fn validate_process_port_artifact_ref(artifact_ref: &str) -> Result<(), AbiError> {
    if artifact_ref.is_empty() || artifact_ref.trim() != artifact_ref {
        return Err(AbiError {
            code: AbiErrorCode::OutputValidationFailed,
            message: "process-port artifact_ref must be non-empty without surrounding whitespace"
                .to_string(),
            provider: None,
            operation: None,
        });
    }
    if artifact_ref.chars().any(char::is_control) {
        return Err(AbiError {
            code: AbiErrorCode::OutputValidationFailed,
            message: "process-port artifact_ref must not contain control characters".to_string(),
            provider: None,
            operation: None,
        });
    }
    if !artifact_ref.starts_with('/') || artifact_ref.ends_with('/') {
        return Err(AbiError {
            code: AbiErrorCode::OutputValidationFailed,
            message: "process-port artifact_ref must be an absolute file path".to_string(),
            provider: None,
            operation: None,
        });
    }
    if artifact_ref
        .split(['/', '\\'])
        .any(|segment| segment == "..")
    {
        return Err(AbiError {
            code: AbiErrorCode::OutputValidationFailed,
            message: "process-port artifact_ref must not contain '..' path traversal".to_string(),
            provider: None,
            operation: None,
        });
    }
    Ok(())
}

/// Validate the wire syntax of a `ProcessPortPayload::artifact_ref` `memfd_sealed` path.
///
/// Accepts strictly `/proc/<digits>/fd/<digits>` or `/proc/self/fd/<digits>`.
pub fn validate_process_port_memfd_ref(artifact_ref: &str) -> Result<(), AbiError> {
    validate_process_port_artifact_ref(artifact_ref)?;
    let Some(rest) = artifact_ref.strip_prefix("/proc/") else {
        return Err(AbiError {
            code: AbiErrorCode::OutputValidationFailed,
            message: "process-port memfd_sealed artifact_ref must use /proc/<pid>/fd/<fd>"
                .to_string(),
            provider: None,
            operation: None,
        });
    };
    let Some((pid_part, fd_part)) = rest.split_once("/fd/") else {
        return Err(AbiError {
            code: AbiErrorCode::OutputValidationFailed,
            message: "process-port memfd_sealed artifact_ref must use /proc/<pid>/fd/<fd>"
                .to_string(),
            provider: None,
            operation: None,
        });
    };
    let pid_valid = pid_part == "self"
        || (!pid_part.is_empty() && pid_part.bytes().all(|byte| byte.is_ascii_digit()));
    let fd_valid = !fd_part.is_empty() && fd_part.bytes().all(|byte| byte.is_ascii_digit());
    if !pid_valid || !fd_valid {
        return Err(AbiError {
            code: AbiErrorCode::OutputValidationFailed,
            message: "process-port memfd_sealed artifact_ref must contain numeric pid/fd"
                .to_string(),
            provider: None,
            operation: None,
        });
    }
    Ok(())
}

/// Validate an explicit source projection column list against ABI bounds.
pub fn validate_projected_columns(columns: &[String], limits: AbiLimits) -> Result<(), AbiError> {
    if columns.is_empty() {
        return Err(AbiError {
            code: AbiErrorCode::InvalidParameters,
            message: "projected_columns must be non-empty when present".to_string(),
            provider: None,
            operation: None,
        });
    }
    if columns.len() > MAX_SCHEMA_WORK_ITEMS {
        return Err(AbiError {
            code: AbiErrorCode::LimitExceeded,
            message: "projected_columns exceeds maximum column count".to_string(),
            provider: None,
            operation: None,
        });
    }
    let mut seen = std::collections::BTreeSet::new();
    for column in columns {
        if column.trim().is_empty() {
            return Err(AbiError {
                code: AbiErrorCode::InvalidParameters,
                message: "projected_columns must not contain empty column names".to_string(),
                provider: None,
                operation: None,
            });
        }
        if u64::try_from(column.len()).unwrap_or(u64::MAX) > u64::from(limits.max_name_bytes) {
            return Err(AbiError {
                code: AbiErrorCode::LimitExceeded,
                message: "projected column name exceeds max_name_bytes".to_string(),
                provider: None,
                operation: None,
            });
        }
        if !seen.insert(column.as_str()) {
            return Err(AbiError {
                code: AbiErrorCode::InvalidParameters,
                message: format!("projected_columns contains duplicate column '{column}'"),
                provider: None,
                operation: None,
            });
        }
    }
    Ok(())
}

/// Validate wire invariants for `ProcessPortPayload`: strict `bytes_base64` XOR `artifact_ref`,
/// valid `artifact_ref` syntax when set, transport consistency, and 64 lowercase hex `data_hash`.
pub fn validate_process_port_payload(payload: &ProcessPortPayload) -> Result<(), AbiError> {
    match (&payload.bytes_base64, &payload.artifact_ref) {
        (Some(_), Some(_)) => {
            return Err(AbiError {
                code: AbiErrorCode::OutputValidationFailed,
                message: "process-port payload must not set both bytes_base64 and artifact_ref"
                    .to_string(),
                provider: None,
                operation: None,
            });
        }
        (None, None) => {
            return Err(AbiError {
                code: AbiErrorCode::OutputValidationFailed,
                message:
                    "process-port payload must set exactly one of bytes_base64 or artifact_ref"
                        .to_string(),
                provider: None,
                operation: None,
            });
        }
        (None, Some(artifact_ref)) => match payload.handoff_transport {
            Some(ProcessPortHandoffTransport::MemfdSealed) => {
                validate_process_port_memfd_ref(artifact_ref)?;
            }
            None | Some(ProcessPortHandoffTransport::File0600) => {
                validate_process_port_artifact_ref(artifact_ref)?;
            }
        },
        (Some(_), None) => {
            if payload.handoff_transport.is_some() {
                return Err(AbiError {
                    code: AbiErrorCode::OutputValidationFailed,
                    message: "inline bytes_base64 payload must not set handoff_transport"
                        .to_string(),
                    provider: None,
                    operation: None,
                });
            }
        }
    }
    if !is_lowercase_blake3_hex(&payload.data_hash) {
        return Err(AbiError {
            code: AbiErrorCode::OutputValidationFailed,
            message: "process-port payload data_hash must be 64 lowercase hex characters"
                .to_string(),
            provider: None,
            operation: None,
        });
    }
    Ok(())
}

/// Validate bounded data-plane payload shape.
pub fn validate_data_plane_payload(
    payload: &DataPlanePayload,
    limits: AbiLimits,
) -> Result<(), AbiError> {
    assert!(limits.max_payload_bytes > 0);
    assert!(limits.max_rows > 0);

    if payload.byte_count > limits.max_payload_bytes {
        return Err(AbiError {
            code: AbiErrorCode::LimitExceeded,
            message: "payload byte_count exceeds max_payload_bytes".to_string(),
            provider: None,
            operation: None,
        });
    }
    if let Some(bytes) = &payload.bytes {
        if u64::try_from(bytes.len()).map_or(true, |len| len > limits.max_payload_bytes) {
            return Err(AbiError {
                code: AbiErrorCode::LimitExceeded,
                message: "inline payload bytes exceeds limit".to_string(),
                provider: None,
                operation: None,
            });
        }
    }
    if let Some(row_count) = payload.row_count {
        if row_count > limits.max_rows {
            return Err(AbiError {
                code: AbiErrorCode::LimitExceeded,
                message: "row_count exceeds max_rows".to_string(),
                provider: None,
                operation: None,
            });
        }
    }
    if let Some(artifact_ref) = &payload.artifact_ref {
        if u64::try_from(artifact_ref.len())
            .map_or(true, |len| len > u64::from(limits.max_endpoint_bytes))
        {
            return Err(AbiError {
                code: AbiErrorCode::LimitExceeded,
                message: "artifact_ref exceeds byte limit".to_string(),
                provider: None,
                operation: None,
            });
        }
    }
    Ok(())
}

const fn is_lowercase_blake3_hex(digest: &str) -> bool {
    let bytes = digest.as_bytes();
    if bytes.len() != 64 {
        return false;
    }
    let mut index = 0;
    while index < 64 {
        if !matches!(bytes[index], b'0'..=b'9' | b'a'..=b'f') {
            return false;
        }
        index += 1;
    }
    true
}

impl ProcessPortPayload {
    /// Convert a validated host data-plane payload into a wire payload with base64 bytes.
    pub fn from_data_plane(payload: &DataPlanePayload) -> Result<Self, AbiError> {
        let bytes_base64 = match payload.bytes.as_deref() {
            Some(bytes) => {
                if payload.byte_count != bytes.len() as u64 {
                    return Err(AbiError {
                        code: AbiErrorCode::InvalidParameters,
                        message: "data-plane byte_count does not match inline bytes".to_string(),
                        provider: None,
                        operation: None,
                    });
                }
                let actual_hash = blake3::hash(bytes).to_hex().to_string();
                if payload.data_hash != actual_hash {
                    return Err(AbiError {
                        code: AbiErrorCode::InvalidParameters,
                        message: "data-plane data_hash does not match inline bytes".to_string(),
                        provider: None,
                        operation: None,
                    });
                }
                Some(encode_standard_base64(bytes))
            }
            None => None,
        };
        let wire = Self {
            format: payload.format,
            bytes_base64,
            artifact_ref: payload.artifact_ref.clone(),
            row_count: payload.row_count,
            byte_count: payload.byte_count,
            schema_hash: payload.schema_hash.clone(),
            data_hash: payload.data_hash.clone(),
            batch_index: None,
            is_final: None,
            handoff_transport: None,
        };
        validate_process_port_payload(&wire).map_err(|mut error| {
            error.code = AbiErrorCode::InvalidParameters;
            error
        })?;
        Ok(wire)
    }

    /// Decode a wire payload back into a `DataPlanePayload`, verifying size and BLAKE3 digest.
    pub fn into_data_plane(self, limits: AbiLimits) -> Result<DataPlanePayload, AbiError> {
        validate_process_port_payload(&self)?;
        let bytes = match self.bytes_base64.as_deref() {
            Some(encoded) => {
                let decoded = decode_standard_base64(encoded).map_err(|message| AbiError {
                    code: AbiErrorCode::OutputValidationFailed,
                    message,
                    provider: None,
                    operation: None,
                })?;
                if decoded.len() as u64 != self.byte_count {
                    return Err(AbiError {
                        code: AbiErrorCode::OutputValidationFailed,
                        message: "decoded payload size does not match declared byte_count"
                            .to_string(),
                        provider: None,
                        operation: None,
                    });
                }
                let actual_hash = blake3::hash(&decoded).to_hex().to_string();
                if actual_hash != self.data_hash {
                    return Err(AbiError {
                        code: AbiErrorCode::OutputValidationFailed,
                        message: "decoded payload digest does not match declared data_hash"
                            .to_string(),
                        provider: None,
                        operation: None,
                    });
                }
                Some(decoded)
            }
            None => None,
        };
        let payload = DataPlanePayload {
            format: self.format,
            bytes,
            artifact_ref: self.artifact_ref,
            row_count: self.row_count,
            byte_count: self.byte_count,
            schema_hash: self.schema_hash,
            data_hash: self.data_hash,
        };
        validate_data_plane_payload(&payload, limits)?;
        Ok(payload)
    }
}

const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Canonical RFC 4648 standard base64 encoder with `=` padding.
pub fn encode_standard_base64(input: &[u8]) -> String {
    let mut output = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };
        let s0 = b0 >> 2;
        let s1 = ((b0 & 0x03) << 4) | (b1 >> 4);
        let s2 = ((b1 & 0x0f) << 2) | (b2 >> 6);
        let s3 = b2 & 0x3f;
        output.push(BASE64_ALPHABET[usize::from(s0)] as char);
        output.push(BASE64_ALPHABET[usize::from(s1)] as char);
        if chunk.len() > 1 {
            output.push(BASE64_ALPHABET[usize::from(s2)] as char);
        } else {
            output.push('=');
        }
        if chunk.len() > 2 {
            output.push(BASE64_ALPHABET[usize::from(s3)] as char);
        } else {
            output.push('=');
        }
    }
    output
}

/// Strict canonical RFC 4648 standard base64 decoder rejecting whitespace, bad padding, and non-zero trailing bits.
pub fn decode_standard_base64(input: &str) -> Result<Vec<u8>, String> {
    let bytes = input.as_bytes();
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    if !bytes.len().is_multiple_of(4) {
        return Err("invalid base64 payload length".to_string());
    }
    let mut output = Vec::with_capacity((bytes.len() / 4) * 3);
    let (chunks, remainder) = bytes.as_chunks::<4>();
    debug_assert_eq!(remainder, &b""[..]);
    let total_chunks = chunks.len();
    for (chunk_idx, chunk) in chunks.iter().enumerate() {
        let is_last = chunk_idx + 1 == total_chunks;
        let v0 = decode_base64_sextet(chunk[0])
            .ok_or_else(|| "invalid base64 alphabet byte".to_string())?;
        let v1 = decode_base64_sextet(chunk[1])
            .ok_or_else(|| "invalid base64 alphabet byte".to_string())?;
        if chunk[2] == b'=' {
            if !is_last || chunk[3] != b'=' {
                return Err("malformed base64 padding".to_string());
            }
            if (v1 & 0x0f) != 0 {
                return Err("non-canonical base64 trailing bits".to_string());
            }
            output.push((v0 << 2) | (v1 >> 4));
        } else if chunk[3] == b'=' {
            if !is_last {
                return Err("malformed base64 padding".to_string());
            }
            let v2 = decode_base64_sextet(chunk[2])
                .ok_or_else(|| "invalid base64 alphabet byte".to_string())?;
            if (v2 & 0x03) != 0 {
                return Err("non-canonical base64 trailing bits".to_string());
            }
            output.push((v0 << 2) | (v1 >> 4));
            output.push((v1 << 4) | (v2 >> 2));
        } else {
            let v2 = decode_base64_sextet(chunk[2])
                .ok_or_else(|| "invalid base64 alphabet byte".to_string())?;
            let v3 = decode_base64_sextet(chunk[3])
                .ok_or_else(|| "invalid base64 alphabet byte".to_string())?;
            output.push((v0 << 2) | (v1 >> 4));
            output.push((v1 << 4) | (v2 >> 2));
            output.push((v2 << 6) | v3);
        }
    }
    Ok(output)
}

const fn decode_base64_sextet(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{
        AbiDiagnostic, CacheDecision, DiagnosticSeverity, EndpointMetadata, EndpointMode,
        ExecutionMode, ExecutionReceiptStatus, FieldSchema, ParameterSchema, ProviderAdapterKind,
        ProviderMetadata, PLUGIN_ABI_VERSION,
    };

    fn sample_limits() -> AbiLimits {
        AbiLimits {
            max_name_bytes: 128,
            max_parameters: 32,
            max_plan_depth: 8,
            max_plan_steps: 64,
            max_payload_bytes: 1_048_576,
            max_rows: 10_000,
            max_endpoint_bytes: 256,
        }
    }

    #[test]
    fn invoke_transform_request_and_response_roundtrip() {
        let raw = b"ARROW1-fixture";
        let digest = process_port_blake3_hex(raw);
        let payload = ProcessPortPayload {
            format: DataPlaneFormat::ArrowIpc,
            bytes_base64: Some(encode_standard_base64(raw)),
            artifact_ref: None,
            row_count: Some(3),
            byte_count: raw.len() as u64,
            schema_hash: digest.clone(),
            data_hash: digest.clone(),
            batch_index: Some(0),
            is_final: Some(true),
            handoff_transport: None,
        };
        let request = ProcessPortRequest::InvokeTransform {
            protocol_version: PROCESS_PORT_PROTOCOL_VERSION.to_string(),
            provider: "sample-transform".to_string(),
            endpoint: "normalize_rows".to_string(),
            params: AbiParameterMap::new(),
            input: payload.clone(),
            limits: sample_limits(),
            allowed_capabilities: vec![
                ProviderCapability::TransformExecute,
                ProviderCapability::ProcessSpawn,
            ],
        };
        let req_bytes = encode_process_port_request_json(&request).expect("encode request");
        assert!(std::str::from_utf8(&req_bytes)
            .expect("utf8")
            .contains(r#""op":"invoke_transform""#));
        let decoded_req = decode_process_port_request_json(&req_bytes).expect("decode request");
        assert_eq!(decoded_req, request);

        let schema = TableSchema {
            fields: vec![FieldSchema {
                name: "record_id".to_string(),
                data_type: AbiDataType::Utf8,
                nullable: false,
            }],
        };
        let diag = AbiDiagnostic::new(
            DiagnosticSeverity::Warning,
            "missing_code",
            "field value failed rule check",
            Some("record_id".to_string()),
        )
        .with_row_index(4)
        .with_column("record_id")
        .with_rule_id("R-001")
        .with_fix_hint("supply a valid canonical identifier");

        let response = ProcessPortResponse::InvokeTransform {
            protocol_version: PROCESS_PORT_PROTOCOL_VERSION.to_string(),
            output: payload,
            output_schema: schema,
            receipt: ExecutionReceipt {
                provider: "sample-transform".to_string(),
                provider_version: "0.1.0".to_string(),
                abi_version: PLUGIN_ABI_VERSION.to_string(),
                operation: "normalize_rows".to_string(),
                mode: ExecutionMode::TransformExecute,
                product_kind: None,
                artifact_fingerprint: None,
                manifest_fingerprint: None,
                policy_fingerprint: None,
                runtime_budget_identity: None,
                adapter_fingerprint: None,
                params_hash: digest.clone(),
                input_schema_hash: Some(digest.clone()),
                input_data_hash: Some(digest.clone()),
                plan_hash: None,
                runner_hash: None,
                output_schema_hash: Some(digest.clone()),
                output_data_hash: Some(digest),
                capabilities_used: vec![ProviderCapability::TransformExecute],
                cache_decision: CacheDecision::NotEligible,
                cache_denial_reason: None,
                endpoint_ref: None,
                credential_ref_hash: None,
                idempotency_key: None,
                transaction_ref: None,
                status: ExecutionReceiptStatus::Succeeded,
                diagnostics: vec![diag],
                provenance_edges: Vec::new(),
            },
        };
        let resp_bytes = encode_process_port_response_json(&response).expect("encode response");
        let resp_str = std::str::from_utf8(&resp_bytes).expect("utf8");
        assert!(resp_str.contains(r#""kind":"invoke_transform""#));
        assert!(resp_str.contains(r#""row_index":4"#));
        assert!(resp_str.contains(r#""column":"record_id""#));
        assert!(resp_str.contains(r#""rule_id":"R-001""#));
        assert!(resp_str.contains(r#""fix_hint":"supply a valid canonical identifier""#));
        let decoded_resp = decode_process_port_response_json(&resp_bytes).expect("decode response");
        assert_eq!(decoded_resp, response);
    }

    #[test]
    fn v1_backwards_compatibility_omits_optional_extension_fields() {
        let diag = AbiDiagnostic::new(DiagnosticSeverity::Error, "invalid", "bad value", None);
        let diag_json = serde_json::to_string(&diag).expect("serialize diag");
        assert!(!diag_json.contains("row_index"));
        assert!(!diag_json.contains("column"));
        assert!(!diag_json.contains("rule_id"));
        assert!(!diag_json.contains("fix_hint"));
        let reparsed_diag: AbiDiagnostic = serde_json::from_str(
            r#"{"severity":"error","code":"invalid","message":"bad value","path":null}"#,
        )
        .expect("legacy diagnostic JSON must parse");
        assert_eq!(reparsed_diag, diag);

        let digest = process_port_blake3_hex(b"PAR1");
        let payload = ProcessPortPayload {
            format: DataPlaneFormat::Parquet,
            bytes_base64: Some(encode_standard_base64(b"PAR1")),
            artifact_ref: None,
            row_count: Some(1),
            byte_count: 4,
            schema_hash: digest.clone(),
            data_hash: digest,
            batch_index: None,
            is_final: None,
            handoff_transport: None,
        };
        let payload_json = serde_json::to_string(&payload).expect("serialize payload");
        assert!(!payload_json.contains("batch_index"));
        assert!(!payload_json.contains("is_final"));
        assert!(!payload_json.contains("handoff_transport"));

        let mut manifest = PluginManifest::new(ProviderMetadata {
            name: "sample".to_string(),
            version: "0.1.0".to_string(),
            display_name: "Sample".to_string(),
            description: "Sample".to_string(),
            adapter: ProviderAdapterKind::Process,
            capabilities: vec![ProviderCapability::TransformExecute],
        });
        let manifest_json = serde_json::to_string(&manifest).expect("serialize empty manifest");
        assert!(!manifest_json.contains("transform_endpoints"));

        manifest.transform_endpoints.push(EndpointMetadata {
            name: "validate".to_string(),
            mode: EndpointMode::Transform,
            display_name: "Validate".to_string(),
            description: "Validate rows".to_string(),
            parameter_schema: ParameterSchema {
                fields: Vec::new(),
                allow_extra: false,
            },
            table_schema: TableSchemaRef::Any,
            capabilities: vec![ProviderCapability::TransformExecute],
            sink_declaration: None,
        });
        let with_transform_json =
            serde_json::to_string(&manifest).expect("serialize manifest with transform");
        assert!(with_transform_json.contains(r#""transform_endpoints""#));
        assert!(with_transform_json.contains(r#""mode":"transform""#));
    }

    #[test]
    fn table_schema_validation_helpers_catch_mismatches() {
        let expected = TableSchema {
            fields: vec![
                FieldSchema {
                    name: "id".to_string(),
                    data_type: AbiDataType::Int64,
                    nullable: false,
                },
                FieldSchema {
                    name: "code".to_string(),
                    data_type: AbiDataType::Utf8,
                    nullable: true,
                },
            ],
        };
        validate_table_schema(&expected, sample_limits()).expect("valid schema");

        let matching_superset = TableSchema {
            fields: vec![
                FieldSchema {
                    name: "id".to_string(),
                    data_type: AbiDataType::Int64,
                    nullable: true,
                },
                FieldSchema {
                    name: "code".to_string(),
                    data_type: AbiDataType::Utf8,
                    nullable: true,
                },
                FieldSchema {
                    name: "extra".to_string(),
                    data_type: AbiDataType::Boolean,
                    nullable: true,
                },
            ],
        };
        validate_table_schema_matches(
            &TableSchemaRef::Schema(expected.clone()),
            &matching_superset,
        )
        .expect("superset matches");
        assert!(validate_table_schema_exact(
            &TableSchemaRef::Schema(expected.clone()),
            &matching_superset
        )
        .is_err());

        let wrong_type = TableSchema {
            fields: vec![
                FieldSchema {
                    name: "id".to_string(),
                    data_type: AbiDataType::Utf8,
                    nullable: false,
                },
                FieldSchema {
                    name: "code".to_string(),
                    data_type: AbiDataType::Utf8,
                    nullable: true,
                },
            ],
        };
        let err =
            validate_table_schema_matches(&TableSchemaRef::Schema(expected.clone()), &wrong_type)
                .expect_err("type mismatch must fail");
        assert_eq!(err.code, AbiErrorCode::InvalidSchema);

        let duplicate = TableSchema {
            fields: vec![
                FieldSchema {
                    name: "id".to_string(),
                    data_type: AbiDataType::Int64,
                    nullable: false,
                },
                FieldSchema {
                    name: "id".to_string(),
                    data_type: AbiDataType::Utf8,
                    nullable: true,
                },
            ],
        };
        assert!(validate_table_schema(&duplicate, sample_limits()).is_err());
    }

    #[test]
    fn wave12_streaming_projection_and_memfd_wire_roundtrip() {
        let cap_json = serde_json::to_string(&ProviderCapability::ChunkedStreaming)
            .expect("serialize chunked_streaming");
        assert_eq!(cap_json, r#""chunked_streaming""#);

        assert_eq!(
            serde_json::to_string(&ProcessPortHandoffTransport::File0600)
                .expect("serialize file_0600"),
            r#""file_0600""#
        );
        assert_eq!(
            serde_json::to_string(&ProcessPortHandoffTransport::MemfdSealed)
                .expect("serialize memfd_sealed"),
            r#""memfd_sealed""#
        );

        let raw0 = b"batch-0";
        let raw1 = b"batch-1";
        let h0 = process_port_blake3_hex(raw0);
        let h1 = process_port_blake3_hex(raw1);
        let r0 = stream_rolling_blake3_step(None, 0, &h0);
        let r1 = stream_rolling_blake3_step(Some(&r0), 1, &h1);
        let r1_tampered = stream_rolling_blake3_step(Some(&r0), 1, &h0);
        assert_ne!(r1, r1_tampered);
        assert_eq!(r1.len(), 64);

        let v1_source = ProcessPortRequest::InvokeSource {
            protocol_version: PROCESS_PORT_PROTOCOL_VERSION.to_string(),
            provider: "sample".to_string(),
            endpoint: "rows".to_string(),
            params: AbiParameterMap::new(),
            limits: sample_limits(),
            allowed_capabilities: vec![
                ProviderCapability::SourceRead,
                ProviderCapability::ProcessSpawn,
            ],
            projected_columns: None,
        };
        let v1_json = serde_json::to_string(&v1_source).expect("encode v1 source");
        assert!(!v1_json.contains("projected_columns"));

        let projected_source = ProcessPortRequest::InvokeSource {
            protocol_version: PROCESS_PORT_PROTOCOL_VERSION.to_string(),
            provider: "sample".to_string(),
            endpoint: "rows".to_string(),
            params: AbiParameterMap::new(),
            limits: sample_limits(),
            allowed_capabilities: vec![
                ProviderCapability::SourceRead,
                ProviderCapability::ProcessSpawn,
                ProviderCapability::ChunkedStreaming,
            ],
            projected_columns: Some(vec!["id".to_string(), "code".to_string()]),
        };
        let proj_bytes = encode_process_port_request_json(&projected_source).expect("encode proj");
        let proj_str = std::str::from_utf8(&proj_bytes).expect("utf8");
        assert!(proj_str.contains(r#""projected_columns":["id","code"]"#));
        assert_eq!(
            decode_process_port_request_json(&proj_bytes).expect("decode proj"),
            projected_source
        );
        validate_projected_columns(&["id".to_string(), "code".to_string()], sample_limits())
            .expect("valid projected_columns");
        assert!(validate_projected_columns(&[], sample_limits()).is_err());
        assert!(
            validate_projected_columns(&["id".to_string(), "id".to_string()], sample_limits())
                .is_err()
        );

        let next_req = ProcessPortRequest::InvokeSourceNext {
            protocol_version: PROCESS_PORT_PROTOCOL_VERSION.to_string(),
            provider: "sample".to_string(),
            endpoint: "rows".to_string(),
            batch_index: 1,
            limits: sample_limits(),
        };
        let next_bytes = encode_process_port_request_json(&next_req).expect("encode next");
        assert!(std::str::from_utf8(&next_bytes)
            .expect("utf8")
            .contains(r#""op":"invoke_source_next""#));
        assert_eq!(
            decode_process_port_request_json(&next_bytes).expect("decode next"),
            next_req
        );

        let memfd_payload = ProcessPortPayload {
            format: DataPlaneFormat::ArrowIpc,
            bytes_base64: None,
            artifact_ref: Some("/proc/4242/fd/9".to_string()),
            row_count: Some(2),
            byte_count: 7,
            schema_hash: h0.clone(),
            data_hash: h0.clone(),
            batch_index: Some(0),
            is_final: Some(false),
            handoff_transport: Some(ProcessPortHandoffTransport::MemfdSealed),
        };
        validate_process_port_payload(&memfd_payload).expect("valid memfd payload");

        let mut bad_memfd = memfd_payload.clone();
        bad_memfd.artifact_ref = Some("/etc/passwd".to_string());
        assert!(validate_process_port_payload(&bad_memfd).is_err());

        let sink_batch_req = ProcessPortRequest::InvokeSinkBatch {
            protocol_version: PROCESS_PORT_PROTOCOL_VERSION.to_string(),
            provider: "sample".to_string(),
            endpoint: "sink".to_string(),
            params: AbiParameterMap::new(),
            input: memfd_payload,
            limits: sample_limits(),
            allowed_capabilities: vec![
                ProviderCapability::SinkWrite,
                ProviderCapability::ProcessSpawn,
                ProviderCapability::ChunkedStreaming,
            ],
        };
        let sink_batch_bytes =
            encode_process_port_request_json(&sink_batch_req).expect("encode sink batch");
        assert!(std::str::from_utf8(&sink_batch_bytes)
            .expect("utf8")
            .contains(r#""op":"invoke_sink_batch""#));
        assert_eq!(
            decode_process_port_request_json(&sink_batch_bytes).expect("decode sink batch"),
            sink_batch_req
        );

        let sink_batch_resp = ProcessPortResponse::InvokeSinkBatch {
            protocol_version: PROCESS_PORT_PROTOCOL_VERSION.to_string(),
            batch_index: 0,
            is_final: false,
            rolling_data_hash: r0,
            receipt: None,
        };
        let sink_resp_bytes =
            encode_process_port_response_json(&sink_batch_resp).expect("encode sink batch resp");
        let sink_resp_str = std::str::from_utf8(&sink_resp_bytes).expect("utf8");
        assert!(sink_resp_str.contains(r#""kind":"invoke_sink_batch""#));
        assert!(!sink_resp_str.contains("receipt"));
        assert_eq!(
            decode_process_port_response_json(&sink_resp_bytes).expect("decode sink batch resp"),
            sink_batch_resp
        );
    }

    #[test]
    fn wave16_17_transform_batch_provenance_and_executable_pin_roundtrip() {
        let raw_in = b"ARROW1-in-0";
        let raw_out = b"ARROW1-out-0";
        let h_in = process_port_blake3_hex(raw_in);
        let h_out = process_port_blake3_hex(raw_out);
        let r_in = stream_rolling_blake3_step(None, 0, &h_in);
        let r_out = stream_rolling_blake3_step(None, 0, &h_out);
        let in_payload = ProcessPortPayload {
            format: DataPlaneFormat::ArrowIpc,
            bytes_base64: Some(encode_standard_base64(raw_in)),
            artifact_ref: None,
            row_count: Some(2),
            byte_count: raw_in.len() as u64,
            schema_hash: h_in.clone(),
            data_hash: h_in,
            batch_index: Some(0),
            is_final: Some(true),
            handoff_transport: None,
        };
        let out_payload = ProcessPortPayload {
            format: DataPlaneFormat::ArrowIpc,
            bytes_base64: Some(encode_standard_base64(raw_out)),
            artifact_ref: None,
            row_count: Some(2),
            byte_count: raw_out.len() as u64,
            schema_hash: h_out.clone(),
            data_hash: h_out,
            batch_index: Some(0),
            is_final: Some(true),
            handoff_transport: None,
        };
        let req = ProcessPortRequest::InvokeTransformBatch {
            protocol_version: PROCESS_PORT_PROTOCOL_VERSION.to_string(),
            provider: "sample".to_string(),
            endpoint: "derive".to_string(),
            params: AbiParameterMap::new(),
            input: in_payload,
            limits: sample_limits(),
            allowed_capabilities: vec![
                ProviderCapability::TransformExecute,
                ProviderCapability::ProcessSpawn,
                ProviderCapability::ChunkedStreaming,
            ],
        };
        let req_bytes = encode_process_port_request_json(&req).expect("encode transform batch req");
        assert!(std::str::from_utf8(&req_bytes)
            .expect("utf8")
            .contains(r#""op":"invoke_transform_batch""#));
        assert_eq!(
            decode_process_port_request_json(&req_bytes).expect("decode transform batch req"),
            req
        );

        let edge = AbiProvenanceEdge::new("raw_amount", "net_amount", "formula_multiply")
            .with_rule_id("CALC-001");
        validate_provenance_edges(std::slice::from_ref(&edge), sample_limits())
            .expect("valid provenance edge");
        assert!(validate_provenance_edges(
            &[AbiProvenanceEdge::new("/etc/passwd", "out", "copy")],
            sample_limits()
        )
        .is_err());
        assert!(validate_provenance_edges(
            &[AbiProvenanceEdge::new("a", "", "copy")],
            sample_limits()
        )
        .is_err());

        let schema = TableSchema {
            fields: vec![FieldSchema {
                name: "net_amount".to_string(),
                data_type: AbiDataType::Float64,
                nullable: false,
            }],
        };
        let receipt = ExecutionReceipt {
            provider: "sample".to_string(),
            provider_version: "1.0.0".to_string(),
            abi_version: PLUGIN_ABI_VERSION.to_string(),
            operation: "derive".to_string(),
            mode: ExecutionMode::TransformExecute,
            product_kind: None,
            artifact_fingerprint: None,
            manifest_fingerprint: None,
            policy_fingerprint: None,
            runtime_budget_identity: None,
            adapter_fingerprint: None,
            params_hash: process_port_blake3_hex(b"{}"),
            input_schema_hash: None,
            input_data_hash: Some(r_in.clone()),
            plan_hash: None,
            runner_hash: None,
            output_schema_hash: None,
            output_data_hash: Some(r_out.clone()),
            capabilities_used: vec![
                ProviderCapability::TransformExecute,
                ProviderCapability::ChunkedStreaming,
            ],
            cache_decision: CacheDecision::NotEligible,
            cache_denial_reason: None,
            endpoint_ref: None,
            credential_ref_hash: None,
            idempotency_key: None,
            transaction_ref: None,
            status: ExecutionReceiptStatus::Succeeded,
            diagnostics: Vec::new(),
            provenance_edges: vec![edge],
        };
        let resp = ProcessPortResponse::InvokeTransformBatch {
            protocol_version: PROCESS_PORT_PROTOCOL_VERSION.to_string(),
            batch_index: 0,
            is_final: true,
            rolling_input_data_hash: r_in,
            rolling_output_data_hash: r_out,
            output: out_payload,
            output_schema: schema,
            receipt: Some(receipt),
        };
        let resp_bytes =
            encode_process_port_response_json(&resp).expect("encode transform batch resp");
        let resp_str = std::str::from_utf8(&resp_bytes).expect("utf8");
        assert!(resp_str.contains(r#""kind":"invoke_transform_batch""#));
        assert!(resp_str.contains(r#""provenance_edges""#));
        assert!(resp_str.contains(r#""derivation_op":"formula_multiply""#));
        assert_eq!(
            decode_process_port_response_json(&resp_bytes).expect("decode transform batch resp"),
            resp
        );

        let reader_digest =
            process_port_blake3_reader(&mut std::io::Cursor::new(b"binary-bytes")).expect("hash");
        assert_eq!(reader_digest, process_port_blake3_hex(b"binary-bytes"));
        validate_executable_blake3(&reader_digest).expect("valid 64-hex pin");
        assert!(validate_executable_blake3("ABCD").is_err());
        assert!(validate_executable_blake3(&"A".repeat(64)).is_err());
    }
}
