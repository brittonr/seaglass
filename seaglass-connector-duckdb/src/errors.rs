/// Typed local DuckDB connector diagnostics.
///
/// Provider entry points surface these through
/// [`TransformRegistryError`] with the variant's display text as the reason;
/// the variants stay public so hosts and tests can classify a failure without
/// parsing DuckDB's own error strings.
#[cfg(feature = "duckdb-adapter")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalDuckDbError {
    /// An append payload's column names differ from the destination table's.
    ///
    /// Appends match columns by name, so the sink refuses a payload whose
    /// column set is not exactly the table's before inserting any row.
    AppendColumnSetMismatch {
        /// Table columns the payload does not carry, sorted.
        missing_from_payload: Vec<String>,
        /// Payload columns the table does not have, sorted.
        unexpected_in_payload: Vec<String>,
        /// Payload column names that appear more than once, sorted.
        duplicated_in_payload: Vec<String>,
    },
    /// The database file header carries a storage version number outside the
    /// range the bundled DuckDB library reads; a newer (or much older) DuckDB
    /// release wrote it.
    StorageVersionNumberUnreadable {
        /// Storage version number stored in the file header.
        file_version_number: u64,
        /// Lowest storage version number the bundled library reads.
        readable_min: u64,
        /// Highest storage version number the bundled library reads.
        readable_max: u64,
    },
    /// The database header's storage compatibility version is newer than the
    /// latest one the bundled DuckDB library supports.
    StorageCompatibilityTooNew,
    /// DuckDB reported a library or storage version that is not a plain
    /// version token, or did not report one at all.
    VersionFactUnavailable {
        /// Which fact was missing or malformed (`library` or `storage`).
        fact: &'static str,
    },
}

#[cfg(feature = "duckdb-adapter")]
impl std::fmt::Display for LocalDuckDbError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AppendColumnSetMismatch {
                missing_from_payload,
                unexpected_in_payload,
                duplicated_in_payload,
            } => write!(
                formatter,
                "append refused: payload columns must match the destination table's columns by name \
                 (missing from payload: [{}]; not in table: [{}]; duplicated in payload: [{}])",
                missing_from_payload.join(", "),
                unexpected_in_payload.join(", "),
                duplicated_in_payload.join(", "),
            ),
            Self::StorageVersionNumberUnreadable {
                file_version_number,
                readable_min,
                readable_max,
            } => {
                let relation = if file_version_number > readable_max {
                    "a newer"
                } else {
                    "an older"
                };
                write!(
                    formatter,
                    "unreadable DuckDB storage version: the database file has storage version number \
                     {file_version_number}, but the bundled DuckDB library reads only \
                     {readable_min}..={readable_max}; {relation} DuckDB release wrote it. Export it \
                     with that release (EXPORT DATABASE) and re-import it, or use a Seaglass build \
                     whose DuckDB reads this version"
                )
            }
            Self::StorageCompatibilityTooNew => formatter.write_str(
                "unreadable DuckDB storage version: the database file uses a storage compatibility \
                 version newer than the bundled DuckDB library supports; a newer DuckDB release \
                 wrote it. Export it with that release (EXPORT DATABASE) and re-import it, or use a \
                 Seaglass build whose DuckDB reads this version",
            ),
            Self::VersionFactUnavailable { fact } => write!(
                formatter,
                "DuckDB did not report a plain {fact} version token for the receipt"
            ),
        }
    }
}

#[cfg(feature = "duckdb-adapter")]
impl std::error::Error for LocalDuckDbError {}

#[cfg(feature = "duckdb-adapter")]
impl LocalDuckDbError {
    /// Map the typed diagnostic onto the provider-neutral registry error.
    ///
    /// Column-set refusals are policy denials raised before any write; storage
    /// and version-fact failures are execution failures.
    #[must_use]
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new connector diagnostics must choose denial or failure explicitly"
        )
    )]
    pub fn into_registry_error(self, function: &str) -> TransformRegistryError {
        match self {
            Self::AppendColumnSetMismatch { .. } => local_endpoint_denied(function, self),
            Self::StorageVersionNumberUnreadable { .. }
            | Self::StorageCompatibilityTooNew
            | Self::VersionFactUnavailable { .. } => local_endpoint_failed(function, self),
        }
    }
}

/// Classify a DuckDB open failure caused by a storage version the bundled
/// library cannot read.
///
/// Matches the two messages DuckDB 1.5 raises while reading database headers:
/// the main header's storage version number outside the readable range, and a
/// database header's storage compatibility version above the latest supported
/// one. Any other message returns `None` and stays a generic failure.
#[cfg(feature = "duckdb-adapter")]
#[must_use]
pub fn classify_duckdb_storage_version_error(message: &str) -> Option<LocalDuckDbError> {
    const VERSION_NUMBER_MARKER: &str = "Trying to read a database file with version number ";
    const READABLE_RANGE_MARKER: &str = "but we can only read versions between ";
    const COMPATIBILITY_MARKER: &str =
        "file was written with a storage version greater than the latest version supported";

    if message.contains(COMPATIBILITY_MARKER) {
        return Some(LocalDuckDbError::StorageCompatibilityTooNew);
    }
    let after_version = message.split_once(VERSION_NUMBER_MARKER)?.1;
    let file_version_number = leading_u64(after_version)?;
    let after_range = after_version.split_once(READABLE_RANGE_MARKER)?.1;
    let readable_min = leading_u64(after_range)?;
    let readable_max = leading_u64(after_range.split_once(" and ")?.1)?;
    Some(LocalDuckDbError::StorageVersionNumberUnreadable {
        file_version_number,
        readable_min,
        readable_max,
    })
}

#[cfg(feature = "duckdb-adapter")]
fn leading_u64(text: &str) -> Option<u64> {
    let digits_end = text
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(text.len());
    text[..digits_end].parse().ok()
}
