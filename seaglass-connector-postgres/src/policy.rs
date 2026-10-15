pub const POSTGRES_PROVIDER_NAME: &str = "postgres-database";
pub const POSTGRES_SOURCE_ENDPOINT: &str = "read_postgres";
pub const POSTGRES_SINK_ENDPOINT: &str = "write_postgres";
pub const POSTGRES_ENDPOINT_PARAM: &str = "endpoint_url";
pub const POSTGRES_DATABASE_PARAM: &str = "database";
pub const POSTGRES_SCHEMA_PARAM: &str = "schema";
pub const POSTGRES_TABLE_PARAM: &str = "table";
pub const POSTGRES_QUERY_PARAM: &str = "query";
pub const POSTGRES_CREDENTIAL_REF_PARAM: &str = "credential_ref";
pub const POSTGRES_TLS_MODE_PARAM: &str = "tls_mode";
pub const POSTGRES_FORMAT_PARAM: &str = "format";
pub const POSTGRES_WRITE_MODE_PARAM: &str = "write_mode";
pub const POSTGRES_CONFLICT_POLICY_PARAM: &str = "conflict_policy";
pub const POSTGRES_TRANSACTION_MODE_PARAM: &str = "transaction_mode";
pub const POSTGRES_IDEMPOTENCY_KEY_PARAM: &str = "idempotency_key";
pub const POSTGRES_CONFLICT_TARGET_PARAM: &str = "conflict_target";
pub const POSTGRES_KEY_COLUMNS_PARAM: &str = "key_columns";
pub const POSTGRES_CONFLICT_ACTION_PARAM: &str = "conflict_action";
pub const POSTGRES_UPDATE_COLUMNS_PARAM: &str = "update_columns";
pub const POSTGRES_INCREMENTAL_MODE_PARAM: &str = "incremental_mode";
pub const POSTGRES_CURSOR_COLUMN_PARAM: &str = "cursor_column";
pub const POSTGRES_CURSOR_START_PARAM: &str = "cursor_start";
pub const POSTGRES_CURSOR_END_PARAM: &str = "cursor_end";
pub const POSTGRES_CURSOR_ORDER_PARAM: &str = "cursor_order";
pub const POSTGRES_CURSOR_PAGE_SIZE_PARAM: &str = "cursor_page_size";
pub const POSTGRES_CURSOR_MAX_PAGES_PARAM: &str = "cursor_max_pages";
pub const POSTGRES_CURSOR_POLICY_VERSION_PARAM: &str = "cursor_policy_version";
pub const POSTGRES_BOOKMARK_REF_PARAM: &str = "bookmark_ref";
pub const POSTGRES_INCREMENTAL_FULL: &str = "full_snapshot";
pub const POSTGRES_INCREMENTAL_CURSOR: &str = "cursor_window";
pub const POSTGRES_INCREMENTAL_BOOKMARK: &str = "bookmark_resume";
pub const POSTGRES_CURSOR_ORDER_ASC: &str = "asc";
pub const POSTGRES_CURSOR_ORDER_DESC: &str = "desc";
pub const POSTGRES_TLS_REQUIRE: &str = "require";
pub const POSTGRES_WRITE_APPEND: &str = "append";
pub const POSTGRES_WRITE_OVERWRITE: &str = "overwrite";
pub const POSTGRES_WRITE_UPSERT: &str = "upsert";
pub const POSTGRES_CONFLICT_ERROR: &str = "error";
pub const POSTGRES_CONFLICT_REPLACE: &str = "replace";
pub const POSTGRES_CONFLICT_UPSERT: &str = "upsert";
pub const POSTGRES_CONFLICT_ACTION_UPDATE: &str = "update_columns";
pub const POSTGRES_CONFLICT_ACTION_NOTHING: &str = "do_nothing";
pub const POSTGRES_TRANSACTION_SINGLE: &str = "single_transaction";
pub const POSTGRES_MAX_IDEMPOTENCY_KEY_BYTES: usize = 128;
pub const POSTGRES_MAX_IDENTIFIER_BYTES: usize = 128;
pub const POSTGRES_MAX_COLUMN_LIST_BYTES: usize = 512;
pub const POSTGRES_MAX_CURSOR_BOUND_BYTES: usize = 128;
pub const POSTGRES_MAX_BOOKMARK_REF_BYTES: usize = 256;
pub const POSTGRES_MAX_POLICY_VERSION_BYTES: usize = 128;
pub const POSTGRES_MAX_SECRET_BYTES: usize = 4_096;
pub const POSTGRES_MAX_CREDENTIAL_REF_BYTES: usize = 256;
pub const POSTGRES_MAX_HOST_BYTES: usize = 253;
pub const POSTGRES_MAX_STRING_CELL_BYTES: usize = 65_536;
pub const POSTGRES_DEFAULT_CURSOR_PAGE_ROWS: u64 = 1_000;
pub const POSTGRES_DEFAULT_CURSOR_PAGES: u32 = 1;
pub const POSTGRES_DEFAULT_SCHEMA_FIELDS: u32 = 128;
const POSTGRES_SHARED_POLICY_TIMEOUT_MILLIS: u64 = 30_000;

/// Base host-owned Postgres authority and write policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostgresBasePolicy {
    pub allowed_endpoints: Vec<String>,
    pub allowed_databases: Vec<String>,
    pub allowed_schemas: Vec<String>,
    pub allowed_tables: Vec<String>,
    pub allowed_query_hashes: Vec<String>,
    pub allowed_credential_refs: Vec<String>,
    pub allowed_tls_modes: Vec<String>,
    pub allowed_write_modes: Vec<String>,
    pub allowed_conflict_policies: Vec<String>,
    pub allowed_transaction_modes: Vec<String>,
}

/// Host-owned Postgres schema-discovery and incremental-read policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostgresIncrementalPolicy {
    pub allowed_incremental_modes: Vec<String>,
    pub allowed_cursor_columns: Vec<String>,
    pub allowed_cursor_orderings: Vec<String>,
    pub allowed_cursor_policy_versions: Vec<String>,
    pub allowed_bookmark_hashes: Vec<String>,
    pub max_cursor_page_rows: u64,
    pub max_cursor_pages: u32,
    pub max_schema_fields: u32,
}

impl Default for PostgresIncrementalPolicy {
    fn default() -> Self {
        Self {
            allowed_incremental_modes: vec![POSTGRES_INCREMENTAL_FULL.to_string()],
            allowed_cursor_columns: Vec::new(),
            allowed_cursor_orderings: vec![
                POSTGRES_CURSOR_ORDER_ASC.to_string(),
                POSTGRES_CURSOR_ORDER_DESC.to_string(),
            ],
            allowed_cursor_policy_versions: Vec::new(),
            allowed_bookmark_hashes: Vec::new(),
            max_cursor_page_rows: POSTGRES_DEFAULT_CURSOR_PAGE_ROWS,
            max_cursor_pages: POSTGRES_DEFAULT_CURSOR_PAGES,
            max_schema_fields: POSTGRES_DEFAULT_SCHEMA_FIELDS,
        }
    }
}

/// Host-owned Postgres connector policy. Values are allow-lists and execution
/// policy, never credentials, DSNs, or backend handles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostgresConnectorPolicy {
    pub allowed_endpoints: Vec<String>,
    pub allowed_databases: Vec<String>,
    pub allowed_schemas: Vec<String>,
    pub allowed_tables: Vec<String>,
    pub allowed_query_hashes: Vec<String>,
    pub allowed_credential_refs: Vec<String>,
    pub allowed_tls_modes: Vec<String>,
    pub allowed_write_modes: Vec<String>,
    pub allowed_conflict_policies: Vec<String>,
    pub allowed_transaction_modes: Vec<String>,
    pub allowed_conflict_targets: Vec<String>,
    pub allowed_conflict_actions: Vec<String>,
    pub allowed_key_columns: Vec<String>,
    pub allowed_update_columns: Vec<String>,
    pub allowed_incremental_modes: Vec<String>,
    pub allowed_cursor_columns: Vec<String>,
    pub allowed_cursor_orderings: Vec<String>,
    pub allowed_cursor_policy_versions: Vec<String>,
    pub allowed_bookmark_hashes: Vec<String>,
    pub max_cursor_page_rows: u64,
    pub max_cursor_pages: u32,
    pub max_schema_fields: u32,
}

impl PostgresConnectorPolicy {
    /// Construct a Postgres connector policy from explicit host-owned allow-lists.
    pub fn new(base: PostgresBasePolicy) -> Self {
        Self::with_incremental_policy(base, PostgresIncrementalPolicy::default())
    }

    /// Construct policy with explicit schema-discovery and incremental-read allow-lists.
    pub fn with_incremental_policy(
        base: PostgresBasePolicy,
        incremental: PostgresIncrementalPolicy,
    ) -> Self {
        Self {
            allowed_endpoints: base.allowed_endpoints,
            allowed_databases: base.allowed_databases,
            allowed_schemas: base.allowed_schemas,
            allowed_tables: base.allowed_tables,
            allowed_query_hashes: base.allowed_query_hashes,
            allowed_credential_refs: base.allowed_credential_refs,
            allowed_tls_modes: base.allowed_tls_modes,
            allowed_write_modes: base.allowed_write_modes,
            allowed_conflict_policies: base.allowed_conflict_policies,
            allowed_transaction_modes: base.allowed_transaction_modes,
            allowed_conflict_targets: Vec::new(),
            allowed_conflict_actions: Vec::new(),
            allowed_key_columns: Vec::new(),
            allowed_update_columns: Vec::new(),
            allowed_incremental_modes: incremental.allowed_incremental_modes,
            allowed_cursor_columns: incremental.allowed_cursor_columns,
            allowed_cursor_orderings: incremental.allowed_cursor_orderings,
            allowed_cursor_policy_versions: incremental.allowed_cursor_policy_versions,
            allowed_bookmark_hashes: incremental.allowed_bookmark_hashes,
            max_cursor_page_rows: incremental.max_cursor_page_rows,
            max_cursor_pages: incremental.max_cursor_pages,
            max_schema_fields: incremental.max_schema_fields,
        }
    }
}

/// Deterministic Postgres query-policy failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostgresQueryPolicyError {
    EmptyQuery,
    MultipleStatements,
    NotReadOnlySelect,
    ForbiddenToken { token: &'static str },
}

/// Validate a constrained read-only Postgres query from explicit query text.
pub fn validate_postgres_read_query_policy(query: &str) -> Result<(), PostgresQueryPolicyError> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(PostgresQueryPolicyError::EmptyQuery);
    }
    if trimmed.contains(';') {
        return Err(PostgresQueryPolicyError::MultipleStatements);
    }

    let lowered = trimmed.to_ascii_lowercase();
    if !(lowered.starts_with("select ") || lowered.starts_with("with ")) {
        return Err(PostgresQueryPolicyError::NotReadOnlySelect);
    }

    for token in FORBIDDEN_POSTGRES_READ_QUERY_TOKENS {
        if lowered.contains(token) {
            return Err(PostgresQueryPolicyError::ForbiddenToken { token });
        }
    }
    Ok(())
}

const FORBIDDEN_POSTGRES_READ_QUERY_TOKENS: &[&str] = &[
    "alter",
    "analyze",
    "call",
    "copy",
    "create",
    "delete",
    "drop",
    "execute",
    "grant",
    "insert",
    "listen",
    "load",
    "logical",
    "notify",
    "pg_logical",
    "prepare",
    "publication",
    "reindex",
    "replication",
    "reset",
    "revoke",
    "set",
    "truncate",
    "update",
    "vacuum",
    "wal",
    "wal2json",
];

#[cfg(test)]
mod core_tests {
    use super::*;

    const FORBIDDEN_QUERY: &str = "select id from customers delete";
    const VALID_QUERY: &str = "select id from customers";

    #[test]
    fn postgres_query_policy_accepts_single_read_only_select() {
        validate_postgres_read_query_policy(VALID_QUERY)
            .expect("single read-only SELECT should be accepted");
    }

    #[test]
    fn postgres_query_policy_rejects_forbidden_write_token() {
        let error = validate_postgres_read_query_policy(FORBIDDEN_QUERY)
            .expect_err("write-shaped query must fail closed");

        assert_eq!(
            error,
            PostgresQueryPolicyError::ForbiddenToken { token: "delete" }
        );
    }
}
