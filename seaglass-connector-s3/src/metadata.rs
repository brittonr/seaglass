macro_rules! string_field {
    ($name:expr, $description:expr) => {
        s3_string_field(S3StringField {
            name: $name,
            description: $description,
        })
    };
}

macro_rules! integer_field {
    ($name:expr, $description:expr) => {
        seaglass_registry_model::ParameterField {
            name: $name.to_string(),
            value_type: seaglass_registry_model::ParameterValueType::Integer,
            required: true,
            description: $description.to_string(),
            default_value: None,
        }
    };
}

fn s3_common_authority_fields(
    location: S3StringField<'static>,
) -> Vec<seaglass_registry_model::ParameterField> {
    let fields = vec![
        string_field!(
            S3_ENDPOINT_PARAM,
            "Host-approved S3-compatible endpoint URL"
        ),
        string_field!(S3_REGION_PARAM, "Host-approved object-store region"),
        string_field!(S3_BUCKET_PARAM, "Host-approved object-store bucket"),
        s3_string_field(location),
        string_field!(
            S3_CREDENTIAL_REF_PARAM,
            "Host credential reference, never a raw secret"
        ),
    ];
    debug_assert_eq!(fields.len(), 5);
    debug_assert!(fields.iter().all(|field| field.required));
    fields
}

fn s3_format_field() -> seaglass_registry_model::ParameterField {
    seaglass_registry_model::ParameterField {
        name: S3_FORMAT_PARAM.to_string(),
        value_type: seaglass_registry_model::ParameterValueType::Enum(vec![
            "arrow_ipc".to_string(),
            "parquet".to_string(),
        ]),
        required: true,
        description: "Bounded data-plane artifact format".to_string(),
        default_value: None,
    }
}

fn s3_read_mode_field() -> seaglass_registry_model::ParameterField {
    seaglass_registry_model::ParameterField {
        name: S3_READ_MODE_PARAM.to_string(),
        value_type: seaglass_registry_model::ParameterValueType::Enum(vec![
            S3_READ_MODE_FULL_SCAN.to_string(),
            S3_READ_MODE_OBJECT_WINDOW.to_string(),
            S3_READ_MODE_BOOKMARK_RESUME.to_string(),
        ]),
        required: true,
        description: "Host-approved incremental object-read mode".to_string(),
        default_value: None,
    }
}

fn s3_write_mode_field() -> seaglass_registry_model::ParameterField {
    seaglass_registry_model::ParameterField {
        name: S3_WRITE_MODE_PARAM.to_string(),
        value_type: seaglass_registry_model::ParameterValueType::Enum(vec![
            S3_WRITE_MODE_CREATE_NEW.to_string(),
            S3_WRITE_MODE_OVERWRITE.to_string(),
        ]),
        required: true,
        description: "Explicit object write mode".to_string(),
        default_value: None,
    }
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "parameter field construction allocates owned ABI metadata"
    )
)]
fn s3_object_store_fields(mode: EndpointMode) -> Vec<seaglass_registry_model::ParameterField> {
    let mut fields = s3_common_authority_fields(S3StringField {
        name: S3_KEY_PARAM,
        description: "Object key under an approved prefix",
    });
    fields.push(s3_format_field());
    if mode == EndpointMode::Sink {
        fields.push(s3_write_mode_field());
        fields.push(string_field!(
            S3_IDEMPOTENCY_KEY_PARAM,
            "Optional host-provided idempotency key; receipts store only a hash"
        ));
    }
    fields
}

fn s3_object_store_endpoint(
    name: &str,
    mode: EndpointMode,
    mode_capability: ProviderCapability,
) -> EndpointMetadata {
    debug_assert!(!name.is_empty());
    debug_assert_ne!(mode_capability, ProviderCapability::CredentialRef);
    EndpointMetadata {
        name: name.to_string(),
        mode,
        display_name: name.replace('_', " "),
        description: "Experimental S3-compatible object-store endpoint".to_string(),
        parameter_schema: seaglass_registry_model::ParameterSchema {
            fields: s3_object_store_fields(mode),
            allow_extra: false,
        },
        table_schema: TableSchemaRef::Any,
        capabilities: vec![
            mode_capability,
            ProviderCapability::Network,
            ProviderCapability::CredentialRef,
        ],
        sink_declaration: s3_sink_declaration(mode),
    }
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "the sink declaration constructor allocates owned ABI metadata"
    )
)]
fn s3_sink_declaration(mode: EndpointMode) -> Option<PluginSinkDeclaration> {
    match mode {
        EndpointMode::Source | EndpointMode::Transform => None,
        EndpointMode::Sink => Some(create_overwrite_plugin_sink_declaration()),
    }
}

fn s3_prefix_inventory_fields() -> Vec<seaglass_registry_model::ParameterField> {
    let mut fields = s3_common_authority_fields(S3StringField {
        name: S3_PREFIX_PARAM,
        description: "Object prefix under an approved allow-list",
    });
    fields.push(integer_field!(
        S3_MAX_OBJECTS_PARAM,
        "Host-bounded maximum inventory entries to materialize"
    ));
    fields.push(string_field!(
        S3_CONTINUATION_AFTER_PARAM,
        "Optional prior object key used only as host-approved continuation offset"
    ));
    fields
}

fn s3_prefix_inventory_endpoint() -> EndpointMetadata {
    EndpointMetadata {
        name: S3_OBJECT_STORE_INVENTORY_ENDPOINT.to_string(),
        mode: EndpointMode::Source,
        display_name: "list s3 prefix inventory".to_string(),
        description: "Experimental bounded S3-compatible prefix inventory endpoint".to_string(),
        parameter_schema: seaglass_registry_model::ParameterSchema {
            fields: s3_prefix_inventory_fields(),
            allow_extra: false,
        },
        table_schema: TableSchemaRef::Schema(s3_inventory_schema()),
        capabilities: vec![
            ProviderCapability::SourceRead,
            ProviderCapability::Network,
            ProviderCapability::CredentialRef,
        ],
        sink_declaration: None,
    }
}

fn s3_incremental_fields() -> Vec<seaglass_registry_model::ParameterField> {
    let mut fields = s3_common_authority_fields(S3StringField {
        name: S3_PREFIX_PARAM,
        description: "Object prefix under an approved allow-list",
    });
    fields.extend([
        s3_read_mode_field(),
        s3_format_field(),
        integer_field!(S3_MAX_OBJECTS_PARAM, "Host-bounded maximum objects to read"),
        integer_field!(
            S3_MAX_OBJECT_BYTES_PARAM,
            "Host-bounded maximum bytes per object"
        ),
        integer_field!(
            S3_MAX_AGGREGATE_BYTES_PARAM,
            "Host-bounded maximum aggregate read bytes"
        ),
        string_field!(
            S3_POLICY_VERSION_PARAM,
            "Host-owned S3 incremental policy version identity"
        ),
        string_field!(
            S3_CONTINUATION_AFTER_PARAM,
            "Optional prior object key used only as host-approved continuation offset"
        ),
        string_field!(
            S3_BOOKMARK_REF_PARAM,
            "Optional host-owned bookmark reference; receipts store only a hash"
        ),
    ]);
    debug_assert_eq!(fields.len(), 13);
    debug_assert!(fields.iter().all(|field| !field.name.is_empty()));
    fields
}

fn s3_incremental_object_read_endpoint() -> EndpointMetadata {
    EndpointMetadata {
        name: S3_OBJECT_STORE_INCREMENTAL_READ_ENDPOINT.to_string(),
        mode: EndpointMode::Source,
        display_name: "read s3 incremental objects".to_string(),
        description: "Experimental bounded S3-compatible incremental object-read endpoint"
            .to_string(),
        parameter_schema: seaglass_registry_model::ParameterSchema {
            fields: s3_incremental_fields(),
            allow_extra: false,
        },
        table_schema: TableSchemaRef::Any,
        capabilities: vec![
            ProviderCapability::SourceRead,
            ProviderCapability::Network,
            ProviderCapability::CredentialRef,
        ],
        sink_declaration: None,
    }
}
