//! Pure Studio workbench DTOs for hybrid offload, table diff, Datalog contracts, and `.ncl` sync.

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

const fn default_empty_map<K, V>() -> std::collections::BTreeMap<K, V> {
    std::collections::BTreeMap::new()
}

const fn default_false() -> bool {
    false
}

const fn default_true() -> bool {
    true
}

const fn default_zero_u32() -> u32 {
    0
}

const fn default_zero_u64() -> u64 {
    0
}

const fn default_empty_string() -> String {
    String::new()
}

/// Active execution plane selected for a Studio workbench payload.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OffloadExecutionMode {
    #[default]
    LocalWasm,
    DaemonOffload,
}

impl OffloadExecutionMode {
    /// Human-readable badge label for Studio toolbar and status cards.
    pub const fn badge_label(self) -> &'static str {
        match self {
            Self::LocalWasm => "LOCAL WASM",
            Self::DaemonOffload => "DAEMON OFFLOAD",
        }
    }
}

/// Hybrid browser-vs-daemon offload telemetry rendered in the Studio workbench.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HybridOffloadStatusDto {
    pub execution_mode: OffloadExecutionMode,
    #[serde(default = "default_empty_string")]
    pub policy_mode: String,
    #[serde(default = "default_zero_u64")]
    pub payload_bytes: u64,
    #[serde(default = "default_zero_u64")]
    pub threshold_bytes: u64,
    #[serde(default = "default_false")]
    pub is_daemon_reachable: bool,
    #[serde(default = "default_false")]
    pub is_out_of_core_active: bool,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub chunks_processed: Option<u64>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub rows_out: Option<u64>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub receipt_digest_b3: Option<String>,
    #[serde(default = "default_empty_string")]
    pub reason: String,
}

impl HybridOffloadStatusDto {
    /// Short 12-character BLAKE3 prefix for compact Studio receipt badges.
    pub fn receipt_prefix(&self) -> Option<&str> {
        short_digest_prefix(self.receipt_digest_b3.as_deref())
    }
}

/// Column type drift entry within a semantic table diff summary.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TableDiffTypeChangeDto {
    pub column: String,
    pub left_type: String,
    pub right_type: String,
}

/// Semantic table diff summary rendered in Studio (redacted by default).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TableDiffSummaryDto {
    #[serde(default = "default_empty_string")]
    pub schema_version: String,
    #[serde(default = "default_zero_u64")]
    pub left_rows: u64,
    #[serde(default = "default_zero_u64")]
    pub right_rows: u64,
    #[serde(default = "default_zero_u64")]
    pub added_rows: u64,
    #[serde(default = "default_zero_u64")]
    pub removed_rows: u64,
    #[serde(default = "default_zero_u64")]
    pub modified_rows: u64,
    #[serde(default = "default_zero_u64")]
    pub unchanged_rows: u64,
    #[serde(default = "default_empty_vec")]
    pub added_columns: Vec<String>,
    #[serde(default = "default_empty_vec")]
    pub removed_columns: Vec<String>,
    #[serde(default = "default_empty_vec")]
    pub type_changes: Vec<TableDiffTypeChangeDto>,
    #[serde(default = "default_empty_map")]
    pub column_mutation_counts: std::collections::BTreeMap<String, u64>,
    #[serde(default = "default_true")]
    pub are_values_redacted: bool,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub receipt_digest_b3: Option<String>,
}

impl TableDiffSummaryDto {
    /// Return true when any row or schema drift was detected.
    pub fn has_drift(&self) -> bool {
        self.added_rows > 0
            || self.removed_rows > 0
            || self.modified_rows > 0
            || !self.added_columns.is_empty()
            || !self.removed_columns.is_empty()
            || !self.type_changes.is_empty()
    }

    /// Count total schema-level drift events (added + removed + type changes).
    pub fn schema_drift_count(&self) -> u32 {
        let total = self
            .added_columns
            .len()
            .saturating_add(self.removed_columns.len())
            .saturating_add(self.type_changes.len());
        match u32::try_from(total) {
            Ok(count) => count,
            Err(_) => u32::MAX,
        }
    }

    /// Short 12-character BLAKE3 prefix for compact receipt badges.
    pub fn receipt_prefix(&self) -> Option<&str> {
        short_digest_prefix(self.receipt_digest_b3.as_deref())
    }
}

/// Individual Datalog referential or domain contract finding surfaced in Studio.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DatalogContractViolationDto {
    pub rule_id: String,
    pub target: String,
    pub severity: String,
    pub message: String,
}

/// Datalog verification contract counts and provenance trace summary.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DatalogContractSummaryDto {
    #[serde(default = "default_zero_u32")]
    pub contracts_evaluated: u32,
    #[serde(default = "default_zero_u32")]
    pub contracts_passed: u32,
    #[serde(default = "default_zero_u32")]
    pub contracts_failed: u32,
    #[serde(default = "default_empty_vec")]
    pub provenance_edges: Vec<super::model::StudioProvenanceEdgeDto>,
    #[serde(default = "default_empty_vec")]
    pub violations: Vec<DatalogContractViolationDto>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub receipt_digest_b3: Option<String>,
}

impl DatalogContractSummaryDto {
    /// Short 12-character BLAKE3 prefix for compact receipt badges.
    pub fn receipt_prefix(&self) -> Option<&str> {
        short_digest_prefix(self.receipt_digest_b3.as_deref())
    }
}

/// One minimal span-preserving `.ncl` diff hunk ready for visual preview.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NickelPatchHunkDto {
    pub line_start: u32,
    pub line_end: u32,
    #[serde(default = "default_empty_vec")]
    pub before_lines: Vec<String>,
    #[serde(default = "default_empty_vec")]
    pub after_lines: Vec<String>,
    pub digest_b3: String,
}

impl NickelPatchHunkDto {
    /// Short 12-character BLAKE3 prefix for compact hunk badges.
    pub fn digest_prefix(&self) -> Option<&str> {
        short_digest_prefix(Some(self.digest_b3.as_str()))
    }
}

/// Bidirectional `.ncl` patch diff preview rendered in Studio before applying edits.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NickelPatchPreviewDto {
    #[serde(default = "default_empty_string")]
    pub direction: String,
    #[serde(default = "default_empty_vec")]
    pub hunks: Vec<NickelPatchHunkDto>,
    #[serde(default = "default_zero_u32")]
    pub added_line_count: u32,
    #[serde(default = "default_zero_u32")]
    pub removed_line_count: u32,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub source_digest_b3: Option<String>,
    #[serde(default = "default_false")]
    pub has_unapplied_changes: bool,
}

impl NickelPatchPreviewDto {
    /// Total added plus removed lines across all hunks.
    pub const fn total_changed_lines(&self) -> u32 {
        self.added_line_count
            .saturating_add(self.removed_line_count)
    }

    /// Short 12-character BLAKE3 prefix for the target `.ncl` source digest.
    pub fn source_digest_prefix(&self) -> Option<&str> {
        short_digest_prefix(self.source_digest_b3.as_deref())
    }
}

fn short_digest_prefix(digest: Option<&str>) -> Option<&str> {
    let raw = digest?;
    if raw.len() >= 12 {
        raw.get(..12)
    } else if !raw.is_empty() {
        Some(raw)
    } else {
        None
    }
}
