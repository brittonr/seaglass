pub struct PostgresRequestTarget<'a> {
    pub endpoint: &'a str,
    pub database: &'a str,
    pub schema: &'a str,
    pub credential_ref: &'a str,
    pub tls_mode: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostgresReadShape<'a> {
    Table { table: &'a str },
    Query { query: &'a str, query_hash: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostgresIncrementalShape<'a> {
    FullSnapshot,
    CursorWindow {
        cursor: PostgresCursorPage<'a>,
        start: &'a str,
        end: &'a str,
    },
    BookmarkResume {
        cursor: PostgresCursorPage<'a>,
        bookmark_hash: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostgresCursorPage<'a> {
    pub cursor_column: &'a str,
    pub ordering: &'a str,
    pub page_rows: u64,
    pub max_pages: u32,
    pub policy_version: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostgresWriteShape<'a> {
    pub table: &'a str,
    pub write_mode: &'a str,
    pub conflict_policy: &'a str,
    pub transaction_mode: &'a str,
    pub conflict: Option<PostgresConflictShape<'a>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostgresConflictShape<'a> {
    pub target: &'a str,
    pub key_columns: Vec<&'a str>,
    pub action: &'a str,
    pub update_columns: Vec<&'a str>,
}
