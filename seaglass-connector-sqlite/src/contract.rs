pub const LOCAL_SQLITE_PROVIDER_NAME: &str = "seaglass-local-sqlite";
pub const LOCAL_SQLITE_SOURCE_ENDPOINT: &str = "read_local_sqlite";
pub const LOCAL_SQLITE_SINK_ENDPOINT: &str = "write_local_sqlite";
pub const LOCAL_SQLITE_PATH_PARAM: &str = "database_path";
pub const LOCAL_SQLITE_TABLE_PARAM: &str = "table";
pub const LOCAL_SQLITE_COLUMNS_PARAM: &str = "columns";
pub const LOCAL_SQLITE_QUERY_PARAM: &str = "query";
pub const LOCAL_SQLITE_TEXT_COLUMNS_PARAM: &str = "text_columns";
pub const LOCAL_SQLITE_FORMAT_PARAM: &str = "format";
pub const LOCAL_SQLITE_WRITE_MODE_PARAM: &str = "write_mode";

const LOCAL_SQLITE_SOURCE_FUNCTION: &str = "sqlite source";
const LOCAL_SQLITE_SINK_FUNCTION: &str = "sqlite sink";
const LOCAL_SQLITE_SINK_SCOPE: &str = "sqlite-table";
const LOCAL_SQLITE_SOURCE_ARTIFACT: &str = "sqlite-source.parquet";
const LOCAL_SQLITE_HASH_PREFIX_HEX_CHARS: usize = 16;
const LOCAL_SQLITE_MAX_IDENTIFIER_BYTES: usize = 128;
const LOCAL_SQLITE_MAX_COLUMNS: usize = 256;
const LOCAL_SQLITE_DATABASE_EXTENSIONS: &[&str] = &["sqlite", "sqlite3", "db"];

/// Name and operator description of one endpoint parameter.
#[derive(Debug, Clone, Copy)]
struct SqliteFieldDoc {
    name: &'static str,
    description: &'static str,
}

const SQLITE_PATH_FIELD: SqliteFieldDoc = SqliteFieldDoc {
    name: LOCAL_SQLITE_PATH_PARAM,
    description: "Relative .sqlite/.sqlite3/.db path under the host-approved provider root",
};
const SQLITE_FORMAT_FIELD: SqliteFieldDoc = SqliteFieldDoc {
    name: LOCAL_SQLITE_FORMAT_PARAM,
    description: "Bounded data-plane payload format",
};

fn parameter_field(
    doc: SqliteFieldDoc,
    value_type: seaglass_registry_model::ParameterValueType,
    required: bool,
) -> seaglass_registry_model::ParameterField {
    debug_assert!(!doc.name.is_empty());
    debug_assert!(!doc.description.is_empty());
    seaglass_registry_model::ParameterField {
        name: doc.name.to_string(),
        value_type,
        required,
        description: doc.description.to_string(),
        default_value: None,
    }
}

fn string_field(doc: SqliteFieldDoc, required: bool) -> seaglass_registry_model::ParameterField {
    parameter_field(
        doc,
        seaglass_registry_model::ParameterValueType::String,
        required,
    )
}

fn string_array_field(doc: SqliteFieldDoc) -> seaglass_registry_model::ParameterField {
    parameter_field(
        doc,
        seaglass_registry_model::ParameterValueType::Array(Box::new(
            seaglass_registry_model::ParameterValueType::String,
        )),
        false,
    )
}

fn enum_field(doc: SqliteFieldDoc, values: &[&str]) -> seaglass_registry_model::ParameterField {
    parameter_field(
        doc,
        seaglass_registry_model::ParameterValueType::Enum(
            values.iter().map(ToString::to_string).collect(),
        ),
        true,
    )
}

fn local_sqlite_source_fields() -> Vec<seaglass_registry_model::ParameterField> {
    vec![
        string_field(SQLITE_PATH_FIELD, true),
        string_field(
            SqliteFieldDoc {
                name: LOCAL_SQLITE_TABLE_PARAM,
                description: "Table to read; mutually exclusive with query",
            },
            false,
        ),
        string_array_field(SqliteFieldDoc {
            name: LOCAL_SQLITE_COLUMNS_PARAM,
            description: "Optional column projection for table reads",
        }),
        string_field(
            SqliteFieldDoc {
                name: LOCAL_SQLITE_QUERY_PARAM,
                description: "Optional single read-only SELECT; mutually exclusive with table",
            },
            false,
        ),
        string_array_field(SqliteFieldDoc {
            name: LOCAL_SQLITE_TEXT_COLUMNS_PARAM,
            description: "Result columns read as text instead of failing on mixed storage classes",
        }),
        enum_field(SQLITE_FORMAT_FIELD, &["parquet"]),
    ]
}

fn local_sqlite_sink_fields() -> Vec<seaglass_registry_model::ParameterField> {
    vec![
        string_field(SQLITE_PATH_FIELD, true),
        string_field(
            SqliteFieldDoc {
                name: LOCAL_SQLITE_TABLE_PARAM,
                description: "Destination table",
            },
            true,
        ),
        enum_field(SQLITE_FORMAT_FIELD, &["parquet"]),
        enum_field(
            SqliteFieldDoc {
                name: LOCAL_SQLITE_WRITE_MODE_PARAM,
                description: "Explicit table write mode; the whole payload commits in one transaction",
            },
            &["create_new", "replace", "append"],
        ),
    ]
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "endpoint metadata allocates owned strings, vectors, and sink declarations"
    )
)]
fn local_sqlite_endpoint(mode: EndpointMode) -> EndpointMetadata {
    let (name, fields, capabilities, sink_declaration) = match mode {
        EndpointMode::Source | EndpointMode::Transform => (
            LOCAL_SQLITE_SOURCE_ENDPOINT,
            local_sqlite_source_fields(),
            local_sqlite_source_capabilities(),
            None,
        ),
        EndpointMode::Sink => (
            LOCAL_SQLITE_SINK_ENDPOINT,
            local_sqlite_sink_fields(),
            local_sqlite_sink_capabilities(),
            Some(transactional_plugin_sink_declaration(LOCAL_SQLITE_SINK_SCOPE)),
        ),
    };
    debug_assert!(!fields.is_empty());
    debug_assert_eq!(capabilities.len(), 2);
    EndpointMetadata {
        name: name.to_string(),
        mode,
        display_name: name.replace('_', " "),
        description: "Static-native local SQLite source/sink endpoint".to_string(),
        parameter_schema: seaglass_registry_model::ParameterSchema {
            fields,
            allow_extra: false,
        },
        table_schema: TableSchemaRef::Any,
        capabilities,
        sink_declaration,
    }
}

fn local_sqlite_source_capabilities() -> Vec<ProviderCapability> {
    vec![
        ProviderCapability::SourceRead,
        ProviderCapability::FilesystemRead,
    ]
}

fn local_sqlite_sink_capabilities() -> Vec<ProviderCapability> {
    vec![
        ProviderCapability::SinkWrite,
        ProviderCapability::FilesystemWrite,
    ]
}
