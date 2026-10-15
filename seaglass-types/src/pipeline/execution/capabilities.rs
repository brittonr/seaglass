//! Explicit execution capability inventory for pipeline runtime boundaries.
//!
//! The data in this module is pure and deterministic. Runtime shells own the
//! actual clock reads, ID minting, file handles, network clients, cache backends,
//! and future remote execution transports.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

const REQUIRED_CAPABILITY_COUNT: usize = 6;

/// Side-effect class that must remain owned by an imperative shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionCapability {
    Clock,
    RandomnessAndIds,
    FileIo,
    NetworkIo,
    Cache,
    RemoteExecution,
}

impl ExecutionCapability {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "capability codes are exhaustive so new effect classes require an explicit stable code"
        )
    )]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Clock => "clock",
            Self::RandomnessAndIds => "randomness_ids",
            Self::FileIo => "file_io",
            Self::NetworkIo => "network_io",
            Self::Cache => "cache",
            Self::RemoteExecution => "remote_execution",
        }
    }
}

/// Current implementation status for a capability boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionCapabilityStatus {
    Supported,
    Preview,
    FutureOnly,
}

/// Audited surface that uses or will use an execution capability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionCapabilitySurface {
    pub capability: ExecutionCapability,
    pub status: ExecutionCapabilityStatus,
    pub shell_owner: &'static str,
    pub deterministic_core: &'static str,
    pub current_surfaces: Vec<&'static str>,
    pub replay_contract: &'static str,
}

impl ExecutionCapabilitySurface {
    pub fn validate(&self) -> Result<(), ExecutionCapabilityAuditError> {
        if self.shell_owner.is_empty() {
            return Err(ExecutionCapabilityAuditError::MissingShellOwner {
                capability: self.capability,
            });
        }
        if self.deterministic_core.is_empty() {
            return Err(ExecutionCapabilityAuditError::MissingDeterministicCore {
                capability: self.capability,
            });
        }
        if self.current_surfaces.is_empty() {
            return Err(ExecutionCapabilityAuditError::MissingSurface {
                capability: self.capability,
            });
        }
        if self.replay_contract.is_empty() {
            return Err(ExecutionCapabilityAuditError::MissingReplayContract {
                capability: self.capability,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ExecutionCapabilityAuditError {
    #[error("missing required execution capability {capability:?}")]
    MissingRequiredCapability { capability: ExecutionCapability },
    #[error("duplicate execution capability {capability:?}")]
    DuplicateCapability { capability: ExecutionCapability },
    #[error("execution capability {capability:?} has no shell owner")]
    MissingShellOwner { capability: ExecutionCapability },
    #[error("execution capability {capability:?} has no deterministic core boundary")]
    MissingDeterministicCore { capability: ExecutionCapability },
    #[error("execution capability {capability:?} has no current or planned surface")]
    MissingSurface { capability: ExecutionCapability },
    #[error("execution capability {capability:?} has no replay contract")]
    MissingReplayContract { capability: ExecutionCapability },
}

pub fn canonical_execution_capabilities() -> [ExecutionCapability; REQUIRED_CAPABILITY_COUNT] {
    [
        ExecutionCapability::Clock,
        ExecutionCapability::RandomnessAndIds,
        ExecutionCapability::FileIo,
        ExecutionCapability::NetworkIo,
        ExecutionCapability::Cache,
        ExecutionCapability::RemoteExecution,
    ]
}

pub fn execution_capability_inventory() -> Vec<ExecutionCapabilitySurface> {
    vec![
        ExecutionCapabilitySurface {
            capability: ExecutionCapability::Clock,
            status: ExecutionCapabilityStatus::Supported,
            shell_owner: "runtime/web/CLI shells capture wall-clock timestamps before calling deterministic constructors",
            deterministic_core: "pipeline fingerprints, refactor records, transcript grammar, and artifact replay validation take caller-provided time or omit time entirely",
            current_surfaces: vec![
                "seaglass-runtime export timestamp wrappers",
                "web/viewmodel command constructors with *_at entry points",
                "file/cache cleanup helpers with *_at entry points",
            ],
            replay_contract: "wall-clock timestamps are receipt metadata, not semantic pipeline identity inputs unless an execution option explicitly opts in",
        },
        ExecutionCapabilitySurface {
            capability: ExecutionCapability::RandomnessAndIds,
            status: ExecutionCapabilityStatus::Supported,
            shell_owner: "web/CLI shells mint UUIDs, docking IDs, validation IDs, and fixture/session IDs before passing stable values inward",
            deterministic_core: "shared pipeline/refactor/provenance types store supplied identifiers and never mint random IDs",
            current_surfaces: vec![
                "seaglass-web/src/ids.rs",
                "refactor session ids supplied by callers",
                "transcript fixtures use deterministic in-process names",
            ],
            replay_contract: "randomly minted identifiers must be materialized in durable inputs before fingerprinting or replay; core replay never calls an RNG",
        },
        ExecutionCapabilitySurface {
            capability: ExecutionCapability::FileIo,
            status: ExecutionCapabilityStatus::Supported,
            shell_owner: "native CLI/runtime/data-io shells open paths, read bytes, write outputs, and create backups",
            deterministic_core: "format support classification, fingerprints, provenance records, and transcript parsing operate on supplied data and metadata",
            current_surfaces: vec![
                "seaglass-data-io file boundary helpers",
                "pipeline CSV/Parquet source-sink runtime matrix",
                "operator audit receipt artifacts",
            ],
            replay_contract: "file bytes or content hashes become explicit inputs; path recognition alone is not executable support or replay authority",
        },
        ExecutionCapabilitySurface {
            capability: ExecutionCapability::NetworkIo,
            status: ExecutionCapabilityStatus::Preview,
            shell_owner: "connector, browser, RPC, and future sync shells own network clients and credentials",
            deterministic_core: "runtime identity, typed provenance, and transcript fixtures model network-derived data only after it is captured as typed inputs or redacted receipts",
            current_surfaces: vec![
                "browser/ABP dogfood evidence",
                "connector readiness matrices",
                "bounded native RPC and p2p dogfood profiles",
            ],
            replay_contract: "network observations must be captured as redacted typed artifacts or fixtures before deterministic replay; core pipeline identity does not perform network I/O",
        },
        ExecutionCapabilitySurface {
            capability: ExecutionCapability::Cache,
            status: ExecutionCapabilityStatus::Supported,
            shell_owner: "cache backends own storage, eviction, lookup, and write side effects",
            deterministic_core: "cache keys and typed provenance validation are pure comparisons over behavior/input/schema/report/execution-option identities",
            current_surfaces: vec![
                "seaglass-pipeline native cache",
                "external cache replay validation",
                "dogfood cache-regression profile",
            ],
            replay_contract: "cache hits are advisory and must be rejected when typed artifact provenance mismatches expected behavior or schema",
        },
        ExecutionCapabilitySurface {
            capability: ExecutionCapability::RemoteExecution,
            status: ExecutionCapabilityStatus::FutureOnly,
            shell_owner: "future remote execution shell will own dependency sync, transport, credentials, and remote scheduling",
            deterministic_core: "current code defines local content-addressed identities plus pure hash-addressed dependency sync preconditions",
            current_surfaces: vec![
                "docs/remote-dependency-sync.md",
                "seaglass-types::pipeline::remote_dependency_sync",
                "typed artifact provenance records",
                "executable transcript fixtures for local replay",
            ],
            replay_contract: "remote execution is not implemented; RemoteDependencySyncPreconditions must validate hash-addressed dependency availability before any future scheduler runs",
        },
    ]
}

pub fn validate_execution_capability_inventory(
    inventory: &[ExecutionCapabilitySurface],
) -> Result<(), ExecutionCapabilityAuditError> {
    let mut seen = BTreeSet::new();
    for surface in inventory {
        if !seen.insert(surface.capability) {
            return Err(ExecutionCapabilityAuditError::DuplicateCapability {
                capability: surface.capability,
            });
        }
        surface.validate()?;
    }

    for capability in canonical_execution_capabilities() {
        if !seen.contains(&capability) {
            return Err(ExecutionCapabilityAuditError::MissingRequiredCapability { capability });
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_covers_all_required_shell_owned_capabilities() -> Result<(), String> {
        let inventory = execution_capability_inventory();

        validate_execution_capability_inventory(&inventory).map_err(|err| err.to_string())?;

        let capabilities = inventory
            .iter()
            .map(|surface| surface.capability)
            .collect::<BTreeSet<_>>();
        let expected = canonical_execution_capabilities()
            .into_iter()
            .collect::<BTreeSet<_>>();

        if capabilities != expected {
            return Err(format!(
                "capability inventory mismatch: expected {expected:?}, actual {capabilities:?}"
            ));
        }

        Ok(())
    }

    #[test]
    fn inventory_keeps_remote_execution_as_future_only() -> Result<(), String> {
        let inventory = execution_capability_inventory();
        let remote = inventory
            .iter()
            .find(|surface| surface.capability == ExecutionCapability::RemoteExecution)
            .ok_or_else(|| "remote execution capability missing".to_string())?;

        if remote.status != ExecutionCapabilityStatus::FutureOnly {
            return Err(format!(
                "remote execution status should be FutureOnly, got {:?}",
                remote.status
            ));
        }

        if !remote.replay_contract.contains("not implemented") {
            return Err(format!(
                "remote replay contract should deny implementation claims: {}",
                remote.replay_contract
            ));
        }

        Ok(())
    }

    #[test]
    fn audit_rejects_duplicate_or_incomplete_capabilities() -> Result<(), String> {
        let mut duplicate = execution_capability_inventory();
        let clock = duplicate
            .iter()
            .find(|surface| surface.capability == ExecutionCapability::Clock)
            .ok_or_else(|| "clock capability missing".to_string())?
            .clone();
        duplicate.push(clock);
        let duplicate_err = validate_execution_capability_inventory(&duplicate)
            .expect_err("duplicate capability should fail audit");
        if !matches!(
            duplicate_err,
            ExecutionCapabilityAuditError::DuplicateCapability {
                capability: ExecutionCapability::Clock
            }
        ) {
            return Err(format!("unexpected duplicate error: {duplicate_err}"));
        }

        let mut incomplete = execution_capability_inventory();
        incomplete.retain(|surface| surface.capability != ExecutionCapability::Cache);
        let missing_err = validate_execution_capability_inventory(&incomplete)
            .expect_err("missing cache capability should fail audit");
        if !matches!(
            missing_err,
            ExecutionCapabilityAuditError::MissingRequiredCapability {
                capability: ExecutionCapability::Cache
            }
        ) {
            return Err(format!(
                "unexpected missing-capability error: {missing_err}"
            ));
        }

        Ok(())
    }

    #[test]
    fn audit_rejects_each_incomplete_capability_field() -> Result<(), String> {
        let complete = execution_capability_inventory()
            .into_iter()
            .find(|surface| surface.capability == ExecutionCapability::Clock)
            .ok_or_else(|| "clock capability missing".to_string())?;

        let mut no_shell = complete.clone();
        no_shell.shell_owner = "";
        assert_capability_error(
            no_shell.validate(),
            ExecutionCapabilityAuditError::MissingShellOwner {
                capability: ExecutionCapability::Clock,
            },
        )?;

        let mut no_core = complete.clone();
        no_core.deterministic_core = "";
        assert_capability_error(
            no_core.validate(),
            ExecutionCapabilityAuditError::MissingDeterministicCore {
                capability: ExecutionCapability::Clock,
            },
        )?;

        let mut no_surface = complete.clone();
        no_surface.current_surfaces.clear();
        assert_capability_error(
            no_surface.validate(),
            ExecutionCapabilityAuditError::MissingSurface {
                capability: ExecutionCapability::Clock,
            },
        )?;

        let mut no_contract = complete;
        no_contract.replay_contract = "";
        assert_capability_error(
            no_contract.validate(),
            ExecutionCapabilityAuditError::MissingReplayContract {
                capability: ExecutionCapability::Clock,
            },
        )?;

        Ok(())
    }

    fn assert_capability_error(
        result: Result<(), ExecutionCapabilityAuditError>,
        expected: ExecutionCapabilityAuditError,
    ) -> Result<(), String> {
        match result {
            Ok(()) => Err(format!("expected {expected}, got success")),
            Err(actual) if actual == expected => Ok(()),
            Err(actual) => Err(format!("expected {expected}, got {actual}")),
        }
    }
}
