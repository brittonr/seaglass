macro_rules! postgres_enum_field {
    ($name:expr, $values:expr, $required:expr, $description:expr) => {
        seaglass_registry_model::ParameterField {
            name: $name.to_string(),
            value_type: seaglass_registry_model::ParameterValueType::Enum($values),
            required: $required,
            description: $description.to_string(),
            default_value: None,
        }
    };
}

macro_rules! postgres_integer_field {
    ($name:expr, $description:expr) => {
        seaglass_registry_model::ParameterField {
            name: $name.to_string(),
            value_type: seaglass_registry_model::ParameterValueType::Integer,
            required: false,
            description: $description.to_string(),
            default_value: None,
        }
    };
}

fn postgres_common_fields() -> Vec<seaglass_registry_model::ParameterField> {
    let fields = vec![
        postgres_string_field!(
            POSTGRES_ENDPOINT_PARAM,
            "Host-approved Postgres endpoint URL"
        ),
        postgres_string_field!(POSTGRES_DATABASE_PARAM, "Host-approved database name"),
        postgres_string_field!(POSTGRES_SCHEMA_PARAM, "Host-approved schema name"),
        postgres_string_field!(
            POSTGRES_CREDENTIAL_REF_PARAM,
            "Host credential reference, never raw credential material or a DSN"
        ),
        postgres_enum_field!(
            POSTGRES_TLS_MODE_PARAM,
            vec![POSTGRES_TLS_REQUIRE.to_string()],
            true,
            "Host-approved TLS mode"
        ),
        postgres_enum_field!(
            POSTGRES_FORMAT_PARAM,
            vec!["arrow_ipc".to_string(), "parquet".to_string()],
            true,
            "Bounded data-plane artifact format"
        ),
    ];
    debug_assert_eq!(fields.len(), 6);
    debug_assert!(fields.iter().all(|field| field.required));
    fields
}

fn postgres_source_fields() -> Vec<seaglass_registry_model::ParameterField> {
    let mut fields = postgres_common_fields();
    fields.extend([
        postgres_string_field!(
            POSTGRES_TABLE_PARAM,
            "Approved table name for table-mode reads"
        ),
        postgres_string_field!(
            POSTGRES_QUERY_PARAM,
            "Constrained read-only SQL; policy stores/compares only a stable hash"
        ),
        postgres_string_field!(
            POSTGRES_INCREMENTAL_MODE_PARAM,
            "Optional incremental mode: full_snapshot, cursor_window, or bookmark_resume"
        ),
        postgres_string_field!(
            POSTGRES_CURSOR_COLUMN_PARAM,
            "Host-approved cursor column for cursor-window reads"
        ),
        postgres_string_field!(
            POSTGRES_CURSOR_START_PARAM,
            "Cursor-window lower bound token"
        ),
        postgres_string_field!(POSTGRES_CURSOR_END_PARAM, "Cursor-window upper bound token"),
        postgres_string_field!(
            POSTGRES_CURSOR_ORDER_PARAM,
            "Host-approved deterministic cursor ordering: asc or desc"
        ),
        postgres_integer_field!(
            POSTGRES_CURSOR_PAGE_SIZE_PARAM,
            "Host-approved maximum rows per cursor page"
        ),
        postgres_integer_field!(
            POSTGRES_CURSOR_MAX_PAGES_PARAM,
            "Host-approved bound on page requests per execution"
        ),
        postgres_string_field!(
            POSTGRES_CURSOR_POLICY_VERSION_PARAM,
            "Host-owned cursor policy version identity; receipts store only a hash"
        ),
        postgres_string_field!(
            POSTGRES_BOOKMARK_REF_PARAM,
            "Host-issued bookmark reference; receipts store only a hash"
        ),
    ]);
    debug_assert_eq!(fields.len(), 17);
    debug_assert!(fields.iter().all(|field| !field.name.is_empty()));
    fields
}

fn postgres_sink_fields() -> Vec<seaglass_registry_model::ParameterField> {
    let mut fields = postgres_common_fields();
    fields.extend([
        postgres_string_field!(POSTGRES_TABLE_PARAM, "Approved destination table name"),
        postgres_enum_field!(
            POSTGRES_WRITE_MODE_PARAM,
            vec![
                POSTGRES_WRITE_APPEND.to_string(),
                POSTGRES_WRITE_OVERWRITE.to_string(),
            ],
            true,
            "Explicit table write mode"
        ),
        postgres_enum_field!(
            POSTGRES_CONFLICT_POLICY_PARAM,
            vec![
                POSTGRES_CONFLICT_ERROR.to_string(),
                POSTGRES_CONFLICT_REPLACE.to_string(),
            ],
            true,
            "Explicit conflict policy"
        ),
        postgres_enum_field!(
            POSTGRES_TRANSACTION_MODE_PARAM,
            vec![POSTGRES_TRANSACTION_SINGLE.to_string()],
            true,
            "Explicit transaction boundary"
        ),
        postgres_string_field!(
            POSTGRES_IDEMPOTENCY_KEY_PARAM,
            "Optional host-provided idempotency key; receipts store only a hash"
        ),
    ]);
    debug_assert_eq!(fields.len(), 11);
    debug_assert!(fields.iter().all(|field| !field.name.is_empty()));
    fields
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "capability contract construction allocates an owned vector"
    )
)]
fn postgres_capability_contract(
    mode: EndpointMode,
    mode_capability: ProviderCapability,
) -> Vec<ProviderCapability> {
    let mut capabilities = vec![
        mode_capability,
        ProviderCapability::Network,
        ProviderCapability::CredentialRef,
    ];
    if mode == EndpointMode::Sink {
        capabilities.push(ProviderCapability::TransactionalWrite);
    }
    capabilities
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "endpoint metadata construction allocates owned ABI fields"
    )
)]
fn postgres_endpoint(
    name: &str,
    mode: EndpointMode,
    mode_capability: ProviderCapability,
) -> EndpointMetadata {
    debug_assert!(!name.is_empty());
    debug_assert_ne!(mode_capability, ProviderCapability::CredentialRef);
    let fields = match mode {
        EndpointMode::Source | EndpointMode::Transform => postgres_source_fields(),
        EndpointMode::Sink => postgres_sink_fields(),
    };
    EndpointMetadata {
        name: name.to_string(),
        mode,
        display_name: name.replace('_', " "),
        description: "Experimental Postgres source/sink endpoint".to_string(),
        parameter_schema: seaglass_registry_model::ParameterSchema {
            fields,
            allow_extra: false,
        },
        table_schema: TableSchemaRef::Any,
        capabilities: postgres_capability_contract(mode, mode_capability),
        sink_declaration: postgres_sink_declaration(mode),
    }
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "the sink declaration constructor allocates owned ABI metadata"
    )
)]
fn postgres_sink_declaration(mode: EndpointMode) -> Option<PluginSinkDeclaration> {
    match mode {
        EndpointMode::Source | EndpointMode::Transform => None,
        EndpointMode::Sink => Some(transactional_plugin_sink_declaration("postgres-table")),
    }
}
