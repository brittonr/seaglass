/// Host-owned MySQL connector policy. Every value is an allow-list entry, never
/// a credential, DSN, or connection handle.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MysqlConnectorPolicy {
    /// `mysql://host:port` endpoint identities.
    pub allowed_endpoints: Vec<String>,
    pub allowed_databases: Vec<String>,
    /// Tables approved for table reads and sink writes.
    pub allowed_tables: Vec<String>,
    /// `hash_redacted` of each approved, trimmed read query.
    pub allowed_query_hashes: Vec<String>,
    /// `cred://` references the host resolves to credentials outside the provider.
    pub allowed_credential_refs: Vec<String>,
    /// `require` and, only for hosts that accept plaintext, `disabled`.
    pub allowed_tls_modes: Vec<String>,
    pub allowed_write_modes: Vec<String>,
}

/// Explicit MySQL sink write modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MysqlWriteMode {
    CreateNew,
    Replace,
    Append,
}

impl MysqlWriteMode {
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "each write mode must name its own wire value"
        )
    )]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CreateNew => MYSQL_WRITE_CREATE_NEW,
            Self::Replace => MYSQL_WRITE_REPLACE,
            Self::Append => MYSQL_WRITE_APPEND,
        }
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "each write mode must map to an explicit shared sink mode"
        )
    )]
    const fn shared(self) -> SharedSinkWriteMode {
        match self {
            Self::CreateNew => SharedSinkWriteMode::Create,
            Self::Replace => SharedSinkWriteMode::Overwrite,
            Self::Append => SharedSinkWriteMode::Append,
        }
    }
}

/// Parameter names that only ever carry raw authority, refused before any other check.
const MYSQL_RAW_AUTHORITY_PARAMS: &[&str] = &[
    "user",
    "username",
    "pass",
    "passwd",
    "pwd",
    "dsn",
    "url",
    "uri",
    "connection_url",
    "auth",
];

/// Refuse raw credential, DSN, or user parameters, and any parameter the endpoint does not declare.
fn ensure_no_raw_mysql_authority(
    function: &str,
    params: &std::collections::BTreeMap<String, AbiValue>,
    declared: &[&str],
) -> RegistryResult<()> {
    ensure_no_raw_secret_params(function, params)?;
    let has_raw_key = params
        .keys()
        .any(|key| MYSQL_RAW_AUTHORITY_PARAMS.contains(&key.to_ascii_lowercase().as_str()));
    if has_raw_key {
        return Err(local_endpoint_denied(
            function,
            "raw MySQL credentials, user names, and DSNs are not accepted; pass credential_ref",
        ));
    }
    if params.keys().any(|key| !declared.contains(&key.as_str())) {
        return Err(local_endpoint_denied(
            function,
            "request carries a parameter this MySQL endpoint does not declare",
        ));
    }
    Ok(())
}

/// Plain ASCII identifiers only (letters, digits, underscore; no leading digit).
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "stable character enumeration is not const-compatible"
    )
)]
fn is_mysql_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MYSQL_MAX_IDENTIFIER_BYTES
        && value.chars().enumerate().all(|(index, character)| {
            character == '_'
                || character.is_ascii_alphanumeric() && (index > 0 || !character.is_ascii_digit())
        })
}

/// An identifier plus the parameter label used in its diagnostic.
#[derive(Debug, Clone, Copy)]
struct MysqlIdentifier<'a> {
    label: &'static str,
    value: &'a str,
}

fn validate_mysql_identifier(function: &str, identifier: MysqlIdentifier<'_>) -> RegistryResult<()> {
    if is_mysql_identifier(identifier.value) {
        return Ok(());
    }
    Err(local_endpoint_denied(
        function,
        format!(
            "{} must be a plain identifier (ASCII letters, digits, underscore; at most 64 bytes)",
            identifier.label
        ),
    ))
}

/// Quote a validated identifier with backticks, doubling embedded backticks.
fn quote_mysql_identifier(identifier: &str) -> String {
    format!("`{}`", identifier.replace('`', "``"))
}

/// Parse `mysql://host:port`; userinfo, paths, queries, and fragments are refused.
fn parse_mysql_endpoint(function: &str, endpoint: &str) -> RegistryResult<(String, u16)> {
    let denied = |reason: &str| local_endpoint_denied(function, reason);
    let rest = endpoint
        .strip_prefix("mysql://")
        .ok_or_else(|| denied("MySQL endpoint identity must use mysql://host:port"))?;
    let has_extra = ['@', '/', '?', '#'].iter().any(|marker| rest.contains(*marker));
    if has_extra {
        return Err(denied(
            "MySQL endpoint identity must not contain userinfo, path, query, or fragment",
        ));
    }
    let (host, port_text) = rest
        .rsplit_once(':')
        .ok_or_else(|| denied("MySQL endpoint identity must include an explicit port"))?;
    let is_host_valid = !host.is_empty()
        && host.len() <= MYSQL_MAX_HOST_BYTES
        && host
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '.'));
    if !is_host_valid {
        return Err(denied("MySQL endpoint host is not a conservative host identity"));
    }
    let port = port_text
        .parse::<u16>()
        .map_err(|_| denied("MySQL endpoint port must be numeric"))?;
    if port == 0 {
        return Err(denied("MySQL endpoint port must be positive"));
    }
    debug_assert!(!host.is_empty());
    debug_assert!(port > 0);
    Ok((host.to_string(), port))
}

fn validate_mysql_credential_ref(function: &str, value: &str) -> RegistryResult<()> {
    let is_valid = value.starts_with("cred://")
        && value.len() <= MYSQL_MAX_CREDENTIAL_REF_BYTES
        && !has_secret_shaped_material(value)
        && !value.contains('@');
    if is_valid {
        Ok(())
    } else {
        Err(local_endpoint_denied(
            function,
            "MySQL credential_ref must be a bounded cred:// host reference",
        ))
    }
}

/// Keywords that write, lock, reach the server filesystem, or run code.
const MYSQL_FORBIDDEN_QUERY_WORDS: &[&str] = &[
    "alter", "analyze", "call", "create", "deallocate", "delete", "do", "drop", "execute",
    "flush", "grant", "handler", "insert", "install", "into", "kill", "load", "load_file",
    "lock", "optimize", "outfile", "dumpfile", "prepare", "purge", "rename", "repair",
    "reset", "revoke", "set", "show", "shutdown", "sleep", "benchmark", "truncate", "uninstall",
    "unlock", "update", "get_lock", "release_lock", "sys_exec", "sys_eval",
];

/// Refuse anything but one read-only SELECT before it reaches the server.
///
/// The textual gate is one of three layers: reads run as prepared statements
/// (one statement only) inside a `START TRANSACTION READ ONLY`.
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "string trimming, lowercasing, and owned diagnostics are not const-compatible"
    )
)]
fn validate_mysql_read_query(query: &str) -> RegistryResult<String> {
    let trimmed = query.trim();
    let lowered = trimmed.to_ascii_lowercase();
    let mut words = lowered
        .split(|character: char| character != '_' && !character.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty());
    let first_word = words.next().unwrap_or_default();
    let has_read_prefix = first_word == "select" || first_word == "with";
    let has_forbidden_word = words.any(|word| MYSQL_FORBIDDEN_QUERY_WORDS.contains(&word));
    let has_comment_or_terminator =
        trimmed.contains(';') || trimmed.contains("--") || trimmed.contains("/*") || trimmed.contains('#');
    let is_denied = trimmed.is_empty() || has_comment_or_terminator || !has_read_prefix;
    if is_denied || has_forbidden_word {
        return Err(local_endpoint_denied(
            MYSQL_SOURCE_FUNCTION,
            "query must be one read-only SELECT without comments, locking, file, or mutation keywords",
        ));
    }
    Ok(trimmed.to_string())
}

/// Read an optional array-of-identifiers parameter; any other shape is refused.
fn mysql_identifier_list(
    function: &str,
    params: &std::collections::BTreeMap<String, AbiValue>,
    name: &'static str,
) -> RegistryResult<Vec<String>> {
    let Some(value) = params.get(name) else {
        return Ok(Vec::new());
    };
    let AbiValue::Array(items) = value else {
        return Err(local_endpoint_denied(function, format!("{name} must be an array of column names")));
    };
    if items.len() > MYSQL_MAX_COLUMNS {
        return Err(local_endpoint_denied(function, format!("{name} lists more than 256 column names")));
    }
    let names = items
        .iter()
        .map(|item| match item {
            AbiValue::String(column) => {
                validate_mysql_identifier(function, MysqlIdentifier { label: name, value: column })?;
                Ok(column.clone())
            }
            _ => Err(local_endpoint_denied(function, format!("{name} must be an array of column names"))),
        })
        .collect::<RegistryResult<Vec<String>>>()?;
    let has_repeat = names
        .iter()
        .enumerate()
        .any(|(index, column)| names[..index].iter().any(|earlier| earlier.eq_ignore_ascii_case(column)));
    if has_repeat {
        return Err(local_endpoint_denied(function, format!("{name} repeats a column")));
    }
    debug_assert!(names.len() <= MYSQL_MAX_COLUMNS);
    Ok(names)
}
