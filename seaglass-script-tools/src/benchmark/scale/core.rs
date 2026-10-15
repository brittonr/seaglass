//! Deterministic policy and receipt contracts for benchmark scale rails.

pub const PROFILE_SCHEMA: &str = "seaglass.benchmark-scale-profiles.v1";
pub const RECEIPT_SCHEMA: &str = "seaglass.benchmark-scale-receipt.v1";
const HASH_HEX_LENGTH: usize = 64;
const MAX_PROFILE_COUNT: usize = 16;
const MILLISECONDS_PER_SECOND: u128 = 1_000;

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ProfileCatalog {
    pub schema: String,
    pub profiles: Vec<ScaleProfile>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct ScaleProfile {
    pub id: String,
    pub dataset: String,
    pub source: String,
    pub revision: String,
    pub cache_path: String,
    pub format: DatasetFormat,
    pub identity: DatasetIdentityPolicy,
    pub caps: ResourceCaps,
    pub executor: ExecutorProfile,
}

#[derive(Debug, Clone, Copy, serde::Deserialize, serde::Serialize, PartialEq, Eq)]
pub enum DatasetFormat {
    #[serde(rename = "1brc-semicolon")]
    OneBrcSemicolon,
    #[serde(rename = "parquet")]
    Parquet,
    #[serde(rename = "csv")]
    Csv,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct DatasetIdentityPolicy {
    pub mode: IdentityMode,
    pub digest: String,
}

#[derive(Debug, Clone, Copy, serde::Deserialize, serde::Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum IdentityMode {
    Pinned,
    Sidecar,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct ResourceCaps {
    pub max_rows: u64,
    pub max_bytes: u64,
    pub max_seconds: u64,
    pub memory_mb: usize,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct ExecutorProfile {
    pub streaming: bool,
    pub memory_tracking: bool,
    pub caching: bool,
    pub chunk_rows: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdmissionDecision {
    Dormant,
    Execute,
}

pub fn decide_admission(
    profile_requested: bool,
    opt_in: bool,
) -> Result<AdmissionDecision, String> {
    match (profile_requested, opt_in) {
        (false, false) => Ok(AdmissionDecision::Dormant),
        (true, true) => Ok(AdmissionDecision::Execute),
        (false, true) => Err("--opt-in requires --profile".to_string()),
        (true, false) => Err("scale profile requires explicit --opt-in".to_string()),
    }
}

pub fn validate_catalog(catalog: &ProfileCatalog) -> Result<(), String> {
    if catalog.schema != PROFILE_SCHEMA {
        return Err(format!(
            "unsupported scale profile schema `{}`",
            catalog.schema
        ));
    }
    if catalog.profiles.is_empty() || catalog.profiles.len() > MAX_PROFILE_COUNT {
        return Err("scale profile catalog has an invalid profile count".to_string());
    }
    let mut ids = std::collections::HashSet::with_capacity(catalog.profiles.len());
    for profile in &catalog.profiles {
        if !ids.insert(profile.id.as_str()) {
            return Err(format!("duplicate scale profile `{}`", profile.id));
        }
        validate_profile(profile)?;
    }
    Ok(())
}

fn validate_profile(profile: &ScaleProfile) -> Result<(), String> {
    debug_assert!(!profile.id.is_empty());
    debug_assert!(!profile.dataset.is_empty());
    if profile.id.is_empty()
        || profile.dataset.is_empty()
        || profile.source.is_empty()
        || profile.revision.is_empty()
    {
        return Err("scale profile provenance fields must be non-empty".to_string());
    }
    let path = std::path::Path::new(&profile.cache_path);
    if path.is_absolute()
        || !path.components().all(|component| {
            matches!(
                component,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        })
    {
        return Err(format!("profile `{}` has an unsafe cache path", profile.id));
    }
    if profile.caps.max_rows == 0
        || profile.caps.max_bytes == 0
        || profile.caps.max_seconds == 0
        || profile.caps.memory_mb == 0
        || profile.executor.chunk_rows == 0
    {
        return Err(format!("profile `{}` has a zero resource cap", profile.id));
    }
    match profile.identity.mode {
        IdentityMode::Pinned => validate_digest(&profile.identity.digest),
        IdentityMode::Sidecar if profile.identity.digest.is_empty() => Ok(()),
        IdentityMode::Sidecar => Err(format!(
            "profile `{}` sidecar identity must not embed a digest",
            profile.id
        )),
    }
}

pub fn validate_digest(digest: &str) -> Result<(), String> {
    let is_valid = digest.len() == HASH_HEX_LENGTH
        && digest
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase());
    if is_valid {
        Ok(())
    } else {
        Err("expected a 64-character lowercase hexadecimal BLAKE3 digest".to_string())
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ScaleReceipt {
    pub schema: String,
    pub profile_id: String,
    pub dataset: String,
    pub source: String,
    pub revision: String,
    pub dataset_digest: String,
    pub caps: ResourceCaps,
    pub executor: ExecutorProfile,
    pub outcome: String,
    pub rows_observed: u64,
    pub bytes_observed: u64,
    pub elapsed_ms: u128,
    pub node_memory: Vec<NodeMemoryReceipt>,
    pub cache: CacheReceipt,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct NodeMemoryReceipt {
    pub node_id: String,
    pub peak_memory_bytes: u64,
    pub current_memory_bytes: u64,
    pub rows_processed: u32,
    pub columns: u32,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CacheReceipt {
    pub first_run_hits: usize,
    pub first_run_misses: usize,
    pub replay_hits: usize,
    pub replay_misses: usize,
}

pub fn validate_receipt(receipt: &ScaleReceipt) -> Result<(), String> {
    if receipt.schema != RECEIPT_SCHEMA || receipt.outcome != "passed" {
        return Err("scale receipt schema or outcome is invalid".to_string());
    }
    validate_digest(&receipt.dataset_digest)?;
    if receipt.rows_observed == 0 || receipt.rows_observed > receipt.caps.max_rows {
        return Err("scale receipt row count is absent or exceeds its cap".to_string());
    }
    if receipt.bytes_observed == 0 || receipt.bytes_observed > receipt.caps.max_bytes {
        return Err("scale receipt byte count is absent or exceeds its cap".to_string());
    }
    let elapsed_seconds = receipt.elapsed_ms / MILLISECONDS_PER_SECOND;
    if elapsed_seconds > u128::from(receipt.caps.max_seconds) {
        return Err("scale receipt elapsed time exceeds its cap".to_string());
    }
    if receipt.executor.memory_tracking && receipt.node_memory.is_empty() {
        return Err("scale receipt is missing per-node memory observations".to_string());
    }
    let cache_observations = receipt
        .cache
        .first_run_hits
        .saturating_add(receipt.cache.first_run_misses)
        .saturating_add(receipt.cache.replay_hits)
        .saturating_add(receipt.cache.replay_misses);
    if receipt.executor.caching && cache_observations == 0 {
        return Err("scale receipt is missing cache hit/miss observations".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn receipt() -> ScaleReceipt {
        ScaleReceipt {
            schema: RECEIPT_SCHEMA.to_string(),
            profile_id: "small".to_string(),
            dataset: "dataset".to_string(),
            source: "source".to_string(),
            revision: "revision".to_string(),
            dataset_digest: DIGEST.to_string(),
            caps: ResourceCaps {
                max_rows: 10,
                max_bytes: 100,
                max_seconds: 60,
                memory_mb: 64,
            },
            executor: ExecutorProfile {
                streaming: false,
                memory_tracking: true,
                caching: true,
                chunk_rows: 10,
            },
            outcome: "passed".to_string(),
            rows_observed: 10,
            bytes_observed: 100,
            elapsed_ms: 10,
            node_memory: vec![NodeMemoryReceipt {
                node_id: "node".to_string(),
                peak_memory_bytes: 100,
                current_memory_bytes: 100,
                rows_processed: 10,
                columns: 2,
            }],
            cache: CacheReceipt {
                first_run_hits: 0,
                first_run_misses: 1,
                replay_hits: 1,
                replay_misses: 0,
            },
        }
    }

    #[test]
    fn explicit_opt_in_is_required() {
        assert_eq!(
            decide_admission(false, false),
            Ok(AdmissionDecision::Dormant)
        );
        assert_eq!(decide_admission(true, true), Ok(AdmissionDecision::Execute));
        assert!(decide_admission(true, false).is_err());
        assert!(decide_admission(false, true).is_err());
    }

    #[test]
    fn complete_observability_receipt_is_accepted() {
        let receipt = receipt();
        assert!(validate_receipt(&receipt).is_ok());
        assert_eq!(receipt.node_memory.len(), 1);
        assert_eq!(receipt.cache.replay_hits, 1);
    }

    #[test]
    fn missing_memory_or_cache_observations_are_rejected() {
        let mut missing_memory = receipt();
        missing_memory.node_memory.clear();
        assert!(validate_receipt(&missing_memory).is_err());

        let mut missing_cache = receipt();
        missing_cache.cache = CacheReceipt {
            first_run_hits: 0,
            first_run_misses: 0,
            replay_hits: 0,
            replay_misses: 0,
        };
        assert!(validate_receipt(&missing_cache).is_err());
    }
}
