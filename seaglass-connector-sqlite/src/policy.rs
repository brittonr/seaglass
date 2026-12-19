/// Host-approved database file under the provider root.
#[derive(Debug, Clone)]
struct SqliteDatabaseLocation {
    path: std::path::PathBuf,
    root: std::path::PathBuf,
    relative: String,
}

impl SqliteDatabaseLocation {
    /// Resolve symlinks and require the existing database file to stay under the root.
    fn existing_file(&self, function: &str) -> RegistryResult<std::path::PathBuf> {
        let root = canonical_root(function, &self.root)?;
        let resolved = std::fs::canonicalize(&self.path).map_err(|error| {
            local_endpoint_failed(function, format!("database_path is not readable: {error}"))
        })?;
        if !resolved.starts_with(&root) {
            return Err(local_endpoint_denied(
                function,
                "database_path resolves outside the provider root",
            ));
        }
        if !resolved.is_file() {
            return Err(local_endpoint_denied(
                function,
                "database_path must name a regular database file",
            ));
        }
        Ok(resolved)
    }

    /// Resolve the parent directory for a database that may not exist yet.
    fn writable_file(&self, function: &str) -> RegistryResult<SqliteWritableFile> {
        if self.path.exists() {
            return self.existing_file(function).map(|path| SqliteWritableFile {
                path,
                existed: true,
            });
        }
        let root = canonical_root(function, &self.root)?;
        let parent = self.path.parent().ok_or_else(|| {
            local_endpoint_denied(function, "database_path has no parent directory")
        })?;
        let resolved_parent = std::fs::canonicalize(parent).map_err(|error| {
            local_endpoint_failed(
                function,
                format!("database_path parent directory is not available: {error}"),
            )
        })?;
        if !resolved_parent.starts_with(&root) {
            return Err(local_endpoint_denied(
                function,
                "database_path resolves outside the provider root",
            ));
        }
        let file_name = self.path.file_name().ok_or_else(|| {
            local_endpoint_denied(function, "database_path has no file name")
        })?;
        Ok(SqliteWritableFile {
            path: resolved_parent.join(file_name),
            existed: false,
        })
    }
}

#[derive(Debug, Clone)]
struct SqliteWritableFile {
    path: std::path::PathBuf,
    existed: bool,
}

fn canonical_root(function: &str, root: &std::path::Path) -> RegistryResult<std::path::PathBuf> {
    std::fs::canonicalize(root).map_err(|error| {
        local_endpoint_failed(function, format!("provider root is not available: {error}"))
    })
}

fn validate_sqlite_relative_path(
    function: &str,
    requested: &std::path::Path,
) -> RegistryResult<()> {
    debug_assert!(!function.is_empty());
    let has_only_normal_components = requested
        .components()
        .all(|component| matches!(component, std::path::Component::Normal(_)));
    let is_escaping = requested.as_os_str().is_empty()
        || requested.is_absolute()
        || !has_only_normal_components;
    if is_escaping {
        return Err(local_endpoint_denied(
            function,
            "database_path must be a relative path under the provider root",
        ));
    }
    let extension = requested
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if !LOCAL_SQLITE_DATABASE_EXTENSIONS.contains(&extension.as_str()) {
        return Err(local_endpoint_denied(
            function,
            "database_path must end in .sqlite, .sqlite3, or .db",
        ));
    }
    debug_assert!(requested.is_relative());
    Ok(())
}

/// An identifier plus the parameter label used in its diagnostic.
#[derive(Debug, Clone, Copy)]
struct SqliteIdentifier<'a> {
    label: &'static str,
    value: &'a str,
}

/// Accept plain ASCII identifiers only; quoting still escapes them on use.
fn validate_sqlite_identifier(
    function: &str,
    identifier: SqliteIdentifier<'_>,
) -> RegistryResult<()> {
    debug_assert!(!function.is_empty());
    debug_assert!(!identifier.label.is_empty());
    let value = identifier.value;
    let has_valid_start = value
        .chars()
        .next()
        .is_some_and(|character| character == '_' || character.is_ascii_alphabetic());
    let has_valid_characters = value
        .chars()
        .all(|character| character == '_' || character.is_ascii_alphanumeric());
    let is_reserved = value.to_ascii_lowercase().starts_with("sqlite_");
    let is_valid = has_valid_start
        && has_valid_characters
        && !is_reserved
        && value.len() <= LOCAL_SQLITE_MAX_IDENTIFIER_BYTES;
    if is_valid {
        Ok(())
    } else {
        Err(local_endpoint_denied(
            function,
            format!("{} must be a simple SQLite identifier", identifier.label),
        ))
    }
}

fn quote_sqlite_identifier(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}

fn require_parquet_format(
    function: &str,
    params: &std::collections::BTreeMap<String, AbiValue>,
) -> RegistryResult<()> {
    match request_format(function, params)? {
        DataPlaneFormat::Parquet => Ok(()),
        DataPlaneFormat::ArrowIpc => Err(local_endpoint_denied(
            function,
            "SQLite provider supports parquet payloads only",
        )),
    }
}

/// Read an optional array-of-strings parameter; any other shape is refused.
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::ambiguous_params,
        reason = "the diagnostic owner and the parameter key are fixed constants at every call site"
    )
)]
fn string_list_param(
    function: &str,
    params: &std::collections::BTreeMap<String, AbiValue>,
    name: &'static str,
) -> RegistryResult<Vec<String>> {
    debug_assert!(!function.is_empty());
    debug_assert!(!name.is_empty());
    let Some(value) = params.get(name) else {
        return Ok(Vec::new());
    };
    let AbiValue::Array(items) = value else {
        return Err(local_endpoint_denied(
            function,
            format!("{name} must be an array of column names"),
        ));
    };
    if items.len() > LOCAL_SQLITE_MAX_COLUMNS {
        return Err(local_endpoint_denied(
            function,
            format!("{name} lists more than 256 column names"),
        ));
    }
    let mut names: Vec<String> = Vec::with_capacity(items.len());
    for item in items {
        let AbiValue::String(column) = item else {
            return Err(local_endpoint_denied(
                function,
                format!("{name} must be an array of column names"),
            ));
        };
        validate_sqlite_identifier(
            function,
            SqliteIdentifier {
                label: name,
                value: column,
            },
        )?;
        if names.contains(column) {
            return Err(local_endpoint_denied(
                function,
                format!("{name} repeats column {column}"),
            ));
        }
        names.push(column.clone());
    }
    Ok(names)
}
