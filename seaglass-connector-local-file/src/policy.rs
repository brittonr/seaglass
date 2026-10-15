use crate::*;
use seaglass_transform_registry::*;
use std::io::Write;

pub(crate) fn validate_shared_sink(
    request: &SinkRequest,
    root: &std::path::Path,
) -> RegistryResult<()> {
    debug_assert_eq!(request.provider, LOCAL_FILE_PROVIDER_NAME);
    debug_assert_eq!(request.endpoint, LOCAL_FILE_SINK_ENDPOINT);

    let format = match request.input.format {
        DataPlaneFormat::ArrowIpc => SharedSinkFormat::ArrowIpc,
        DataPlaneFormat::Parquet => SharedSinkFormat::Parquet,
    };
    let requested_path = string_param(&request.params, LOCAL_FILE_PATH_PARAM).unwrap_or_default();
    let target_identity = if requested_path.trim().is_empty() {
        String::new()
    } else {
        hash_redacted(requested_path)
    };
    let facts = SharedSinkPolicyFacts {
        target: SharedSinkTargetFacts {
            kind: SharedSinkTargetKind::LocalFile,
            identity: target_identity,
            authority_ref: Some(hash_redacted(&root.to_string_lossy())),
        },
        format,
        write_mode: SharedSinkWriteMode::Create,
        allow_overwrite: false,
        require_idempotency: false,
        idempotency_key: None,
        supports_retry: false,
        timeout_millis: None,
        transaction_ref: None,
        bounds: SharedSinkBoundsFacts {
            max_rows: request.input.row_count,
            max_bytes: Some(request.input.byte_count),
        },
        accepted_schema_columns: Vec::new(),
        redaction_fields: vec![LOCAL_FILE_PATH_PARAM.to_string()],
    };
    ensure_shared_sink_admitted("local file sink", &facts)
}

pub(crate) fn local_file_request_format(
    function: &str,
    params: &std::collections::BTreeMap<String, AbiValue>,
) -> RegistryResult<DataPlaneFormat> {
    match string_param(params, LOCAL_FILE_FORMAT_PARAM) {
        Some("arrow_ipc") => Ok(DataPlaneFormat::ArrowIpc),
        Some("parquet") => Ok(DataPlaneFormat::Parquet),
        Some(_) => Err(local_file_failed(
            function,
            "unsupported local file data-plane format",
        )),
        None => Err(local_file_failed(
            function,
            "missing required format parameter",
        )),
    }
}

pub(crate) fn local_file_row_count_param(
    params: &std::collections::BTreeMap<String, AbiValue>,
) -> RegistryResult<Option<u64>> {
    match params.get(LOCAL_FILE_ROW_COUNT_PARAM) {
        Some(AbiValue::I64(value)) if *value >= 0 => Ok(u64::try_from(*value).ok()),
        Some(AbiValue::I64(_)) => Err(local_file_failed(
            "source",
            "row_count must be non-negative",
        )),
        Some(_) => Err(local_file_failed("source", "row_count must be an integer")),
        None => Ok(None),
    }
}

pub(crate) fn local_file_schema_hash_param(
    params: &std::collections::BTreeMap<String, AbiValue>,
) -> String {
    string_param(params, LOCAL_FILE_SCHEMA_HASH_PARAM)
        .unwrap_or(LOCAL_FILE_DEFAULT_SCHEMA_HASH)
        .to_string()
}

pub(crate) fn local_file_failed(function: &str, reason: impl ToString) -> TransformRegistryError {
    TransformRegistryError::LocalEndpointFailed {
        function: function.to_string(),
        reason: reason.to_string(),
    }
}

pub(crate) fn local_file_denied(function: &str, reason: impl ToString) -> TransformRegistryError {
    TransformRegistryError::LocalEndpointDenied {
        function: function.to_string(),
        reason: reason.to_string(),
    }
}

pub(crate) fn write_local_artifact_bytes(
    path: &std::path::Path,
    bytes: &[u8],
) -> RegistryResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| local_file_failed("sink", error))?;
    }
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| local_file_failed("sink", error))?;
    let write_result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = write_result {
        if path.exists() {
            let _cleanup = std::fs::remove_file(path);
        }
        return Err(local_file_failed("sink", error));
    }
    Ok(())
}
