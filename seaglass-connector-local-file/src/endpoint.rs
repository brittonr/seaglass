use crate::*;
use seaglass_transform_registry::*;

pub(crate) fn sink_ref(request: &SinkRequest) -> String {
    let path_identity = string_param(&request.params, LOCAL_FILE_PATH_PARAM)
        .map(|value| value.to_string())
        .unwrap_or_else(|| "missing".to_string());
    format!(
        "local-file;path={};format={:?};schema_hash={};data_hash={};bytes={};rows={}",
        path_identity,
        request.input.format,
        request.input.schema_hash,
        request.input.data_hash,
        request.input.byte_count,
        request
            .input
            .row_count
            .map(|rows| rows.to_string())
            .unwrap_or_else(|| "unknown".to_string())
    )
}

pub(crate) fn metadata(
    name: &str,
    mode: EndpointMode,
    mode_capability: ProviderCapability,
    filesystem_capability: ProviderCapability,
) -> EndpointMetadata {
    EndpointMetadata {
        name: name.to_string(),
        mode,
        display_name: name.replace('_', " "),
        description: "Static-native local Arrow IPC / Parquet artifact endpoint".to_string(),
        parameter_schema: seaglass_registry_model::ParameterSchema {
            fields: vec![
                seaglass_registry_model::ParameterField {
                    name: LOCAL_FILE_PATH_PARAM.to_string(),
                    value_type: seaglass_registry_model::ParameterValueType::String,
                    required: true,
                    description: "Relative path under the host-approved provider root".to_string(),
                    default_value: None,
                },
                seaglass_registry_model::ParameterField {
                    name: LOCAL_FILE_FORMAT_PARAM.to_string(),
                    value_type: seaglass_registry_model::ParameterValueType::Enum(vec![
                        "arrow_ipc".to_string(),
                        "parquet".to_string(),
                    ]),
                    required: true,
                    description: "Data-plane artifact format".to_string(),
                    default_value: None,
                },
            ],
            allow_extra: true,
        },
        table_schema: TableSchemaRef::Any,
        capabilities: vec![mode_capability, filesystem_capability],
        sink_declaration: sink_declaration(mode),
    }
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "the sink declaration constructor allocates owned ABI metadata"
    )
)]
fn sink_declaration(mode: EndpointMode) -> Option<PluginSinkDeclaration> {
    match mode {
        EndpointMode::Source => None,
        EndpointMode::Sink => Some(create_overwrite_plugin_sink_declaration()),
    }
}
