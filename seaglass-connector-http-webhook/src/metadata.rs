const HTTP_PARAMETER_FIELD_COUNT: usize = 16;
const HTTP_ENDPOINT_CAPABILITY_COUNT: usize = 3;

struct HttpStringFieldSpec<'a> {
    name: &'a str,
    description: &'a str,
}

struct HttpEnumFieldSpec<'a> {
    name: &'a str,
    values: Vec<String>,
    description: &'a str,
}

struct HttpIntegerFieldSpec<'a> {
    name: &'a str,
    description: &'a str,
}

fn http_webhook_endpoint(
    name: &str,
    mode: EndpointMode,
    mode_capability: ProviderCapability,
) -> EndpointMetadata {
    let fields = http_parameter_fields();
    let capabilities = vec![
        mode_capability,
        ProviderCapability::Network,
        ProviderCapability::CredentialRef,
    ];
    debug_assert_eq!(fields.len(), HTTP_PARAMETER_FIELD_COUNT);
    debug_assert_eq!(capabilities.len(), HTTP_ENDPOINT_CAPABILITY_COUNT);
    EndpointMetadata {
        name: name.to_string(),
        mode,
        display_name: name.replace('_', " "),
        description: "Experimental HTTP/webhook endpoint".to_string(),
        parameter_schema: seaglass_registry_model::ParameterSchema {
            fields,
            allow_extra: false,
        },
        table_schema: TableSchemaRef::Any,
        capabilities,
        sink_declaration: http_sink_declaration(mode),
    }
}

fn http_parameter_fields() -> Vec<seaglass_registry_model::ParameterField> {
    let mut fields = Vec::with_capacity(HTTP_PARAMETER_FIELD_COUNT);
    fields.extend(http_identity_fields());
    fields.extend(http_response_fields());
    fields.extend(http_delivery_fields());
    debug_assert_eq!(fields.len(), HTTP_PARAMETER_FIELD_COUNT);
    debug_assert!(fields.capacity() >= HTTP_PARAMETER_FIELD_COUNT);
    fields
}

fn http_identity_fields() -> Vec<seaglass_registry_model::ParameterField> {
    vec![
        http_string_field(HttpStringFieldSpec {
            name: HTTP_TEMPLATE_PARAM,
            description: "Host-approved HTTP/webhook request template identity",
        }),
        http_string_field(HttpStringFieldSpec {
            name: HTTP_ENDPOINT_PARAM,
            description: "Host-approved endpoint identity, never a raw URL",
        }),
        http_enum_field(HttpEnumFieldSpec {
            name: HTTP_METHOD_PARAM,
            values: vec![HTTP_METHOD_GET.to_string(), HTTP_METHOD_POST.to_string()],
            description: "Host-approved HTTP method",
        }),
        http_string_field(HttpStringFieldSpec {
            name: HTTP_CONTENT_TYPE_PARAM,
            description: "Host-approved request/response content type",
        }),
        http_enum_field(HttpEnumFieldSpec {
            name: HTTP_FORMAT_PARAM,
            values: vec!["arrow_ipc".to_string(), "parquet".to_string()],
            description: "Bounded data-plane artifact format",
        }),
    ]
}

fn http_response_fields() -> Vec<seaglass_registry_model::ParameterField> {
    vec![
        http_string_field(HttpStringFieldSpec {
            name: HTTP_RESPONSE_SHAPE_PARAM,
            description: "Host-approved response shape identity for source reads",
        }),
        http_enum_field(HttpEnumFieldSpec {
            name: HTTP_RESPONSE_ENVELOPE_PARAM,
            values: vec![
                HTTP_ENVELOPE_JSON_ARRAY.to_string(),
                HTTP_ENVELOPE_JSON_OBJECT_ROWS.to_string(),
                HTTP_ENVELOPE_NDJSON.to_string(),
                HTTP_ENVELOPE_CSV_HEADER.to_string(),
            ],
            description: "Host-approved response row envelope",
        }),
        http_string_field(HttpStringFieldSpec {
            name: HTTP_RESPONSE_SCHEMA_HASH_PARAM,
            description: "Host-approved response schema hash",
        }),
        http_string_field(HttpStringFieldSpec {
            name: HTTP_RESPONSE_CONTRACT_PARAM,
            description: "Host-approved response contract catalog identity",
        }),
        http_integer_field(HttpIntegerFieldSpec {
            name: HTTP_RESPONSE_MAX_ROWS_PARAM,
            description: "Host-approved maximum shaped response rows",
        }),
        http_enum_field(HttpEnumFieldSpec {
            name: HTTP_PAGINATION_MODE_PARAM,
            values: vec![
                HTTP_PAGINATION_NONE.to_string(),
                HTTP_PAGINATION_PAGE_TOKEN.to_string(),
                HTTP_PAGINATION_CURSOR.to_string(),
            ],
            description: "Host-approved pagination mode for source reads",
        }),
        http_string_field(HttpStringFieldSpec {
            name: HTTP_PAGE_HANDLE_PARAM,
            description: "Optional host-owned opaque page/cursor handle; receipts store only a hash",
        }),
    ]
}

fn http_delivery_fields() -> Vec<seaglass_registry_model::ParameterField> {
    vec![
        http_string_field(HttpStringFieldSpec {
            name: HTTP_CREDENTIAL_REF_PARAM,
            description: "Optional host credential reference, never raw secret material",
        }),
        http_enum_field(HttpEnumFieldSpec {
            name: HTTP_RETRY_POLICY_PARAM,
            values: vec![HTTP_RETRY_NONE.to_string(), HTTP_RETRY_BOUNDED.to_string()],
            description: "Host-approved retry policy: none or bounded",
        }),
        http_integer_field(HttpIntegerFieldSpec {
            name: HTTP_TIMEOUT_MS_PARAM,
            description: "Host-approved request timeout in milliseconds",
        }),
        http_string_field(HttpStringFieldSpec {
            name: HTTP_IDEMPOTENCY_KEY_PARAM,
            description: "Optional host-provided idempotency key; receipts store only a hash",
        }),
    ]
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "the sink declaration constructor allocates owned ABI metadata"
    )
)]
fn http_sink_declaration(mode: EndpointMode) -> Option<PluginSinkDeclaration> {
    match mode {
        EndpointMode::Source | EndpointMode::Transform => None,
        EndpointMode::Sink => Some(append_idempotent_plugin_sink_declaration("http-delivery")),
    }
}

fn http_string_field(spec: HttpStringFieldSpec<'_>) -> seaglass_registry_model::ParameterField {
    seaglass_registry_model::ParameterField {
        name: spec.name.to_string(),
        value_type: seaglass_registry_model::ParameterValueType::String,
        required: !matches!(
            spec.name,
            HTTP_CREDENTIAL_REF_PARAM | HTTP_IDEMPOTENCY_KEY_PARAM | HTTP_PAGE_HANDLE_PARAM
        ),
        description: spec.description.to_string(),
        default_value: None,
    }
}

fn http_enum_field(spec: HttpEnumFieldSpec<'_>) -> seaglass_registry_model::ParameterField {
    seaglass_registry_model::ParameterField {
        name: spec.name.to_string(),
        value_type: seaglass_registry_model::ParameterValueType::Enum(spec.values),
        required: true,
        description: spec.description.to_string(),
        default_value: None,
    }
}

fn http_integer_field(spec: HttpIntegerFieldSpec<'_>) -> seaglass_registry_model::ParameterField {
    seaglass_registry_model::ParameterField {
        name: spec.name.to_string(),
        value_type: seaglass_registry_model::ParameterValueType::Integer,
        required: true,
        description: spec.description.to_string(),
        default_value: None,
    }
}

fn http_used_capabilities(
    mode_capability: ProviderCapability,
    credential_ref: Option<&str>,
) -> Vec<ProviderCapability> {
    let mut capabilities = vec![mode_capability, ProviderCapability::Network];
    if credential_ref.is_some() {
        capabilities.push(ProviderCapability::CredentialRef);
    }
    capabilities
}
