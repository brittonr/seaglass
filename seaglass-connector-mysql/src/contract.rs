pub const MYSQL_PROVIDER_NAME: &str = "mysql-database";
pub const MYSQL_SOURCE_ENDPOINT: &str = "read_mysql";
pub const MYSQL_SINK_ENDPOINT: &str = "write_mysql";
pub const MYSQL_ENDPOINT_PARAM: &str = "endpoint_url";
pub const MYSQL_DATABASE_PARAM: &str = "database";
pub const MYSQL_TABLE_PARAM: &str = "table";
pub const MYSQL_COLUMNS_PARAM: &str = "columns";
pub const MYSQL_QUERY_PARAM: &str = "query";
pub const MYSQL_CREDENTIAL_REF_PARAM: &str = "credential_ref";
pub const MYSQL_TLS_MODE_PARAM: &str = "tls_mode";
pub const MYSQL_FORMAT_PARAM: &str = "format";
pub const MYSQL_BOOLEAN_COLUMNS_PARAM: &str = "boolean_columns";
pub const MYSQL_ZERO_DATES_PARAM: &str = "zero_dates";
pub const MYSQL_WRITE_MODE_PARAM: &str = "write_mode";
pub const MYSQL_TLS_REQUIRE: &str = "require";
pub const MYSQL_TLS_DISABLED: &str = "disabled";
pub const MYSQL_ZERO_DATES_ERROR: &str = "error";
pub const MYSQL_ZERO_DATES_NULL: &str = "null";
pub const MYSQL_WRITE_CREATE_NEW: &str = "create_new";
pub const MYSQL_WRITE_REPLACE: &str = "replace";
pub const MYSQL_WRITE_APPEND: &str = "append";
/// The only storage engine admitted for sink tables: rows must commit or roll back together.
pub const MYSQL_TRANSACTIONAL_ENGINE: &str = "InnoDB";
pub const MYSQL_MAX_IDENTIFIER_BYTES: usize = 64;
pub const MYSQL_MAX_COLUMNS: usize = 256;
pub const MYSQL_MAX_HOST_BYTES: usize = 253;
pub const MYSQL_MAX_CREDENTIAL_REF_BYTES: usize = 256;
pub const MYSQL_MAX_SECRET_BYTES: usize = 4_096;

const MYSQL_SOURCE_FUNCTION: &str = "mysql source";
const MYSQL_SINK_FUNCTION: &str = "mysql sink";
const MYSQL_ADAPTER_FUNCTION: &str = "mysql rust adapter";
const MYSQL_SINK_SCOPE: &str = "mysql-table";
const MYSQL_SOURCE_ARTIFACT: &str = "mysql-source.parquet";

/// Name and operator description of one endpoint parameter.
#[derive(Debug, Clone, Copy)]
struct MysqlFieldDoc {
    name: &'static str,
    description: &'static str,
}

/// Value shape and requirement of one endpoint parameter.
#[derive(Debug, Clone)]
struct MysqlFieldShape {
    value_type: seaglass_registry_model::ParameterValueType,
    required: bool,
}

fn mysql_field(doc: MysqlFieldDoc, shape: MysqlFieldShape) -> seaglass_registry_model::ParameterField {
    debug_assert!(!doc.name.is_empty());
    debug_assert!(!doc.description.is_empty());
    seaglass_registry_model::ParameterField {
        name: doc.name.to_string(),
        value_type: shape.value_type,
        required: shape.required,
        description: doc.description.to_string(),
        default_value: None,
    }
}

fn mysql_string(name: &'static str, description: &'static str, required: bool) -> seaglass_registry_model::ParameterField {
    mysql_field(
        MysqlFieldDoc { name, description },
        MysqlFieldShape {
            value_type: seaglass_registry_model::ParameterValueType::String,
            required,
        },
    )
}

fn mysql_string_list(name: &'static str, description: &'static str) -> seaglass_registry_model::ParameterField {
    mysql_field(
        MysqlFieldDoc { name, description },
        MysqlFieldShape {
            value_type: seaglass_registry_model::ParameterValueType::Array(Box::new(
                seaglass_registry_model::ParameterValueType::String,
            )),
            required: false,
        },
    )
}

fn mysql_enum(doc: MysqlFieldDoc, values: &[&str], required: bool) -> seaglass_registry_model::ParameterField {
    mysql_field(
        doc,
        MysqlFieldShape {
            value_type: seaglass_registry_model::ParameterValueType::Enum(
                values.iter().map(ToString::to_string).collect(),
            ),
            required,
        },
    )
}

fn mysql_common_fields() -> Vec<seaglass_registry_model::ParameterField> {
    vec![
        mysql_string(MYSQL_ENDPOINT_PARAM, "Host-approved mysql://host:port endpoint identity", true),
        mysql_string(MYSQL_DATABASE_PARAM, "Host-approved database name", true),
        mysql_string(
            MYSQL_CREDENTIAL_REF_PARAM,
            "Host credential reference; never a user name, password, or DSN",
            true,
        ),
        mysql_enum(
            MysqlFieldDoc {
                name: MYSQL_TLS_MODE_PARAM,
                description: "Host-approved TLS mode; disabled only where host policy lists it",
            },
            &[MYSQL_TLS_REQUIRE, MYSQL_TLS_DISABLED],
            true,
        ),
        mysql_enum(
            MysqlFieldDoc {
                name: MYSQL_FORMAT_PARAM,
                description: "Bounded data-plane payload format",
            },
            &["parquet"],
            true,
        ),
    ]
}

fn mysql_source_fields() -> Vec<seaglass_registry_model::ParameterField> {
    let mut fields = mysql_common_fields();
    fields.extend([
        mysql_string(MYSQL_TABLE_PARAM, "Approved table to read; mutually exclusive with query", false),
        mysql_string_list(MYSQL_COLUMNS_PARAM, "Optional column projection for table reads"),
        mysql_string(
            MYSQL_QUERY_PARAM,
            "Single read-only SELECT whose hash is host-approved; mutually exclusive with table",
            false,
        ),
        mysql_string_list(
            MYSQL_BOOLEAN_COLUMNS_PARAM,
            "Integer result columns to read as Boolean; values other than 0/1 fail the read",
        ),
        mysql_enum(
            MysqlFieldDoc {
                name: MYSQL_ZERO_DATES_PARAM,
                description: "Zero or partial dates: error (default) fails the read, null maps them to NULL",
            },
            &[MYSQL_ZERO_DATES_ERROR, MYSQL_ZERO_DATES_NULL],
            false,
        ),
    ]);
    fields
}

fn mysql_sink_fields() -> Vec<seaglass_registry_model::ParameterField> {
    let mut fields = mysql_common_fields();
    fields.extend([
        mysql_string(MYSQL_TABLE_PARAM, "Host-approved destination table", true),
        mysql_enum(
            MysqlFieldDoc {
                name: MYSQL_WRITE_MODE_PARAM,
                description: "Explicit write mode; rows commit in one InnoDB transaction",
            },
            &[MYSQL_WRITE_CREATE_NEW, MYSQL_WRITE_REPLACE, MYSQL_WRITE_APPEND],
            true,
        ),
    ]);
    fields
}

fn mysql_source_capabilities() -> Vec<ProviderCapability> {
    vec![
        ProviderCapability::SourceRead,
        ProviderCapability::Network,
        ProviderCapability::CredentialRef,
    ]
}

fn mysql_sink_capabilities() -> Vec<ProviderCapability> {
    vec![
        ProviderCapability::SinkWrite,
        ProviderCapability::Network,
        ProviderCapability::CredentialRef,
        ProviderCapability::TransactionalWrite,
    ]
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "each endpoint mode must name its own parameters and capabilities"
    )
)]
fn mysql_endpoint(mode: EndpointMode) -> EndpointMetadata {
    let (name, fields, capabilities, sink_declaration) = match mode {
        EndpointMode::Source | EndpointMode::Transform => (
            MYSQL_SOURCE_ENDPOINT,
            mysql_source_fields(),
            mysql_source_capabilities(),
            None,
        ),
        EndpointMode::Sink => (
            MYSQL_SINK_ENDPOINT,
            mysql_sink_fields(),
            mysql_sink_capabilities(),
            Some(transactional_plugin_sink_declaration(MYSQL_SINK_SCOPE)),
        ),
    };
    debug_assert!(!fields.is_empty());
    debug_assert!(capabilities.contains(&ProviderCapability::Network));
    EndpointMetadata {
        name: name.to_string(),
        mode,
        display_name: name.replace('_', " "),
        description: "Experimental MySQL/MariaDB source/sink endpoint".to_string(),
        parameter_schema: seaglass_registry_model::ParameterSchema {
            fields,
            allow_extra: false,
        },
        table_schema: TableSchemaRef::Any,
        capabilities,
        sink_declaration,
    }
}
