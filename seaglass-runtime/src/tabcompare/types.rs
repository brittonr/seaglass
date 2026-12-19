//! Public types and error model for the pure-core semantic table diff engine.

/// Canonical schema version stamped on every table diff report and receipt.
pub const TABLE_DIFF_SCHEMA_VERSION: &str = "seaglass.table-diff.v1";

/// Default bounded number of sample cell changes included in a diff report.
pub const DEFAULT_MAX_SAMPLE_CHANGES: usize = 64;

/// Hard upper bound on sample cell changes retained in one diff report.
pub const MAX_SAMPLE_CHANGES_LIMIT: usize = 4_096;

/// Maximum preview character count emitted per cell when `redact_values` is `false`.
pub const MAX_CELL_PREVIEW_CHARS: usize = 120;

/// Options controlling semantic table comparison and redaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableDiffOptions {
    /// Ordered primary key column names; when empty, keyless deterministic alignment is used.
    pub key_columns: Vec<String>,
    /// Maximum number of cell-level sample changes retained in the report.
    pub max_sample_changes: usize,
    /// When `true` (the default), `left_preview` and `right_preview` are omitted (`None`).
    pub redact_values: bool,
}

impl Default for TableDiffOptions {
    fn default() -> Self {
        Self {
            key_columns: Vec::new(),
            max_sample_changes: DEFAULT_MAX_SAMPLE_CHANGES,
            redact_values: true,
        }
    }
}

impl TableDiffOptions {
    /// Clamp `max_sample_changes` to the hard report ceiling.
    pub(crate) fn bounded_sample_count(&self) -> usize {
        self.max_sample_changes.min(MAX_SAMPLE_CHANGES_LIMIT)
    }
}

/// Column type drift observed on a column present in both tables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnTypeChange {
    pub column: String,
    pub left_type: String,
    pub right_type: String,
}

/// Classification for one cell-level sample mutation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellChangeKind {
    Added,
    Removed,
    Modified,
}

impl CellChangeKind {
    /// Stable lowercase snake_case representation for receipts and UI projections.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "every CellChangeKind variant maps to one stable receipt string"
        )
    )]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Removed => "removed",
            Self::Modified => "modified",
        }
    }
}

/// One deterministic, bounded cell-level change sample.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableDiffCellChange {
    /// Canonical BLAKE3 hex digest identifying the aligned row without exposing raw key values.
    pub row_key_hash: String,
    pub column: String,
    pub change_kind: CellChangeKind,
    /// Omitted (`None`) whenever `redact_values` is `true`.
    pub left_preview: Option<String>,
    /// Omitted (`None`) whenever `redact_values` is `true`.
    pub right_preview: Option<String>,
}

/// Canonical semantic table diff report sealed with a BLAKE3 receipt digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableDiffReport {
    pub schema_version: String,
    pub key_columns: Vec<String>,
    pub redact_values: bool,
    pub added_columns: Vec<String>,
    pub removed_columns: Vec<String>,
    pub type_changes: Vec<ColumnTypeChange>,
    pub left_rows: u64,
    pub right_rows: u64,
    pub added_rows: u64,
    pub removed_rows: u64,
    pub modified_rows: u64,
    pub unchanged_rows: u64,
    pub column_mutation_counts: std::collections::BTreeMap<String, u64>,
    pub sample_changes: Vec<TableDiffCellChange>,
    pub receipt_digest_b3: String,
}

impl TableDiffReport {
    /// Return `true` when any schema drift or row mutation was detected.
    pub fn has_drift(&self) -> bool {
        let has_schema_drift = !self.added_columns.is_empty()
            || !self.removed_columns.is_empty()
            || !self.type_changes.is_empty();
        let has_row_drift = self.added_rows > 0 || self.removed_rows > 0 || self.modified_rows > 0;
        has_schema_drift || has_row_drift
    }

    /// Encode this diff report as canonical sorted-key JSON (`seaglass.table-diff.v1`).
    pub fn to_canonical_json(&self) -> String {
        super::receipt::encode_report_json(self, true)
    }
}

/// Structured failure returned by semantic table diff loading or comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableDiffError {
    /// A declared key column name was blank or duplicated.
    InvalidKeyColumn { column: String, reason: String },
    /// A declared key column was missing from either the left or right table.
    MissingKeyColumn { side: &'static str, column: String },
    /// The input format could not be inferred or is not supported for diffing.
    UnsupportedFormat { reason: String },
    /// Input file or payload bytes could not be read or parsed into a table.
    LoadFailed { side: &'static str, reason: String },
}

impl core::fmt::Display for TableDiffError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidKeyColumn { column, reason } => {
                write!(formatter, "invalid diff key column '{column}': {reason}")
            }
            Self::MissingKeyColumn { side, column } => {
                write!(
                    formatter,
                    "diff key column '{column}' is missing from {side} table"
                )
            }
            Self::UnsupportedFormat { reason } => {
                write!(formatter, "unsupported table diff format: {reason}")
            }
            Self::LoadFailed { side, reason } => {
                write!(formatter, "failed to load {side} table for diff: {reason}")
            }
        }
    }
}

impl std::error::Error for TableDiffError {}
