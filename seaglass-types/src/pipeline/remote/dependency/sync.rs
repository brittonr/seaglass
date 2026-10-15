//! Hash-addressed dependency sync preconditions for future remote execution.
//!
//! This module is deliberately pure: it records what a future remote execution
//! shell must prove before scheduling work, but it does not perform network I/O,
//! cache reads, credential checks, or remote scheduling.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Durable contract version for future remote dependency sync preconditions.
pub const REMOTE_DEPENDENCY_SYNC_SCHEMA_VERSION: u32 = 1;

/// Hash identity for a dependency that must be available before remote work can
/// be scheduled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HashAddressedDependencyFingerprint {
    pub canonicalization: String,
    pub algorithm: String,
    pub hex: String,
}

impl HashAddressedDependencyFingerprint {
    pub fn blake3(canonicalization: impl Into<String>, hex: impl Into<String>) -> Self {
        Self {
            canonicalization: canonicalization.into(),
            algorithm: "blake3-256".to_string(),
            hex: hex.into(),
        }
    }

    fn validate(&self, field: &'static str) -> Result<(), RemoteDependencySyncError> {
        if self.canonicalization.is_empty() {
            return Err(RemoteDependencySyncError::MissingCanonicalization { field });
        }
        if self.algorithm.is_empty() {
            return Err(RemoteDependencySyncError::MissingHashAlgorithm { field });
        }
        if self.hex.is_empty() {
            return Err(RemoteDependencySyncError::MissingHash { field });
        }
        Ok(())
    }
}

/// Type of dependency a future remote worker must receive by hash before it can
/// execute a node or replay a transcript-derived job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemoteDependencyKind {
    InputArtifact,
    NodeOutput,
    ValidationReport,
    CacheEntry,
    TranscriptFixture,
}

/// Shell-observed availability for a hash-addressed dependency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemoteDependencyAvailability {
    Available,
    Missing,
    Mismatched {
        actual: HashAddressedDependencyFingerprint,
    },
}

/// One dependency that must be synchronized by content hash before future remote
/// execution scheduling.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HashAddressedRemoteDependency {
    pub dependency_id: String,
    pub kind: RemoteDependencyKind,
    pub fingerprint: HashAddressedDependencyFingerprint,
    pub typed_provenance_schema: String,
    pub produced_by_node_id: Option<String>,
    pub required: bool,
    pub availability: RemoteDependencyAvailability,
}

impl HashAddressedRemoteDependency {
    pub fn validate(&self) -> Result<(), RemoteDependencySyncError> {
        if self.dependency_id.is_empty() {
            return Err(RemoteDependencySyncError::MissingDependencyId);
        }
        self.fingerprint.validate("dependency.fingerprint")?;
        if self.typed_provenance_schema.is_empty() {
            return Err(RemoteDependencySyncError::MissingTypedProvenanceSchema {
                dependency_id: self.dependency_id.clone(),
            });
        }
        match &self.availability {
            RemoteDependencyAvailability::Available => Ok(()),
            RemoteDependencyAvailability::Missing if self.required => {
                Err(RemoteDependencySyncError::RequiredDependencyMissing {
                    dependency_id: self.dependency_id.clone(),
                })
            }
            RemoteDependencyAvailability::Missing => Ok(()),
            RemoteDependencyAvailability::Mismatched { actual } => {
                actual.validate("dependency.actual_fingerprint")?;
                Err(RemoteDependencySyncError::DependencyHashMismatch {
                    dependency_id: self.dependency_id.clone(),
                    expected: self.fingerprint.hex.clone(),
                    actual: actual.hex.clone(),
                })
            }
        }
    }
}

/// Pure precondition record consumed by a future remote execution shell before
/// it may schedule remote work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteDependencySyncPreconditions {
    pub schema_version: u32,
    pub pipeline_fingerprint: HashAddressedDependencyFingerprint,
    pub execution_options_fingerprint: HashAddressedDependencyFingerprint,
    pub dependencies: Vec<HashAddressedRemoteDependency>,
    pub scheduler_capability: String,
    pub transport_capability: String,
    pub credential_boundary: String,
}

impl RemoteDependencySyncPreconditions {
    pub fn validate(&self) -> Result<(), RemoteDependencySyncError> {
        if self.schema_version != REMOTE_DEPENDENCY_SYNC_SCHEMA_VERSION {
            return Err(RemoteDependencySyncError::UnsupportedSchemaVersion {
                expected: REMOTE_DEPENDENCY_SYNC_SCHEMA_VERSION,
                actual: self.schema_version,
            });
        }
        self.pipeline_fingerprint.validate("pipeline_fingerprint")?;
        self.execution_options_fingerprint
            .validate("execution_options_fingerprint")?;
        if self.dependencies.is_empty() {
            return Err(RemoteDependencySyncError::NoDependencies);
        }
        if self.scheduler_capability.is_empty() {
            return Err(RemoteDependencySyncError::MissingSchedulerCapability);
        }
        if self.transport_capability.is_empty() {
            return Err(RemoteDependencySyncError::MissingTransportCapability);
        }
        if self.credential_boundary.is_empty() {
            return Err(RemoteDependencySyncError::MissingCredentialBoundary);
        }

        let mut dependency_ids = BTreeSet::new();
        for dependency in &self.dependencies {
            if !dependency_ids.insert(dependency.dependency_id.as_str()) {
                return Err(RemoteDependencySyncError::DuplicateDependency {
                    dependency_id: dependency.dependency_id.clone(),
                });
            }
            dependency.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RemoteDependencySyncError {
    #[error(
        "unsupported remote dependency sync schema version: expected {expected}, actual {actual}"
    )]
    UnsupportedSchemaVersion { expected: u32, actual: u32 },
    #[error("{field} is missing canonicalization metadata")]
    MissingCanonicalization { field: &'static str },
    #[error("{field} is missing hash algorithm")]
    MissingHashAlgorithm { field: &'static str },
    #[error("{field} is missing hash")]
    MissingHash { field: &'static str },
    #[error("remote dependency is missing dependency_id")]
    MissingDependencyId,
    #[error("remote dependency {dependency_id} is missing typed provenance schema")]
    MissingTypedProvenanceSchema { dependency_id: String },
    #[error("remote dependency sync preconditions include no dependencies")]
    NoDependencies,
    #[error("remote dependency sync preconditions are missing scheduler capability")]
    MissingSchedulerCapability,
    #[error("remote dependency sync preconditions are missing transport capability")]
    MissingTransportCapability,
    #[error("remote dependency sync preconditions are missing credential boundary")]
    MissingCredentialBoundary,
    #[error("duplicate remote dependency {dependency_id}")]
    DuplicateDependency { dependency_id: String },
    #[error("required remote dependency {dependency_id} is missing")]
    RequiredDependencyMissing { dependency_id: String },
    #[error(
        "remote dependency {dependency_id} hash mismatch: expected {expected}, actual {actual}"
    )]
    DependencyHashMismatch {
        dependency_id: String,
        expected: String,
        actual: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn available_hash_addressed_dependencies_satisfy_preconditions() -> Result<(), String> {
        sample_preconditions()
            .validate()
            .map_err(|err| err.to_string())
    }

    #[test]
    fn required_missing_dependency_blocks_future_remote_scheduling() -> Result<(), String> {
        let mut preconditions = sample_preconditions();
        preconditions.dependencies[0].availability = RemoteDependencyAvailability::Missing;

        assert_sync_error(
            preconditions.validate(),
            RemoteDependencySyncError::RequiredDependencyMissing {
                dependency_id: "input.customers.csv".to_string(),
            },
        )
    }

    #[test]
    fn mismatched_dependency_hash_blocks_future_remote_scheduling() -> Result<(), String> {
        let mut preconditions = sample_preconditions();
        preconditions.dependencies[0].availability = RemoteDependencyAvailability::Mismatched {
            actual: fingerprint("actual-hash"),
        };

        assert_sync_error(
            preconditions.validate(),
            RemoteDependencySyncError::DependencyHashMismatch {
                dependency_id: "input.customers.csv".to_string(),
                expected: "input-hash".to_string(),
                actual: "actual-hash".to_string(),
            },
        )
    }

    #[test]
    fn optional_missing_dependency_does_not_block_precondition_validation() -> Result<(), String> {
        let mut preconditions = sample_preconditions();
        preconditions.dependencies.push(optional_cache_dependency());

        preconditions.validate().map_err(|err| err.to_string())
    }

    #[test]
    fn preconditions_cover_all_declared_dependency_kinds() -> Result<(), String> {
        let mut preconditions = sample_preconditions();
        preconditions.dependencies.extend([
            available_dependency(
                "node.normalize.output",
                RemoteDependencyKind::NodeOutput,
                "node-output-hash",
                Some("normalize"),
            ),
            available_dependency(
                "validation.normalize.report",
                RemoteDependencyKind::ValidationReport,
                "validation-report-hash",
                Some("normalize"),
            ),
            available_dependency(
                "transcript.customer-cleanup",
                RemoteDependencyKind::TranscriptFixture,
                "transcript-hash",
                None,
            ),
            optional_cache_dependency(),
        ]);

        preconditions.validate().map_err(|err| err.to_string())
    }

    #[test]
    fn validation_rejects_duplicate_or_incomplete_preconditions() -> Result<(), String> {
        let mut duplicate = sample_preconditions();
        duplicate
            .dependencies
            .push(duplicate.dependencies[0].clone());
        assert_sync_error(
            duplicate.validate(),
            RemoteDependencySyncError::DuplicateDependency {
                dependency_id: "input.customers.csv".to_string(),
            },
        )?;

        let mut missing_transport = sample_preconditions();
        missing_transport.transport_capability.clear();
        assert_sync_error(
            missing_transport.validate(),
            RemoteDependencySyncError::MissingTransportCapability,
        )
    }

    #[test]
    fn validation_rejects_each_documented_precondition_failure() -> Result<(), String> {
        let mut bad_schema = sample_preconditions();
        bad_schema.schema_version = 99;
        assert_sync_error(
            bad_schema.validate(),
            RemoteDependencySyncError::UnsupportedSchemaVersion {
                expected: REMOTE_DEPENDENCY_SYNC_SCHEMA_VERSION,
                actual: 99,
            },
        )?;

        let mut missing_pipeline_hash = sample_preconditions();
        missing_pipeline_hash.pipeline_fingerprint.hex.clear();
        assert_sync_error(
            missing_pipeline_hash.validate(),
            RemoteDependencySyncError::MissingHash {
                field: "pipeline_fingerprint",
            },
        )?;

        let mut missing_dependency_canonicalization = sample_preconditions();
        missing_dependency_canonicalization.dependencies[0]
            .fingerprint
            .canonicalization
            .clear();
        assert_sync_error(
            missing_dependency_canonicalization.validate(),
            RemoteDependencySyncError::MissingCanonicalization {
                field: "dependency.fingerprint",
            },
        )?;

        let mut missing_dependency_hash_algorithm = sample_preconditions();
        missing_dependency_hash_algorithm.dependencies[0]
            .fingerprint
            .algorithm
            .clear();
        assert_sync_error(
            missing_dependency_hash_algorithm.validate(),
            RemoteDependencySyncError::MissingHashAlgorithm {
                field: "dependency.fingerprint",
            },
        )?;

        let mut missing_dependency_hash = sample_preconditions();
        missing_dependency_hash.dependencies[0]
            .fingerprint
            .hex
            .clear();
        assert_sync_error(
            missing_dependency_hash.validate(),
            RemoteDependencySyncError::MissingHash {
                field: "dependency.fingerprint",
            },
        )?;

        let mut missing_execution_algorithm = sample_preconditions();
        missing_execution_algorithm
            .execution_options_fingerprint
            .algorithm
            .clear();
        assert_sync_error(
            missing_execution_algorithm.validate(),
            RemoteDependencySyncError::MissingHashAlgorithm {
                field: "execution_options_fingerprint",
            },
        )?;

        let mut no_dependencies = sample_preconditions();
        no_dependencies.dependencies.clear();
        assert_sync_error(
            no_dependencies.validate(),
            RemoteDependencySyncError::NoDependencies,
        )?;

        let mut missing_scheduler = sample_preconditions();
        missing_scheduler.scheduler_capability.clear();
        assert_sync_error(
            missing_scheduler.validate(),
            RemoteDependencySyncError::MissingSchedulerCapability,
        )?;

        let mut missing_credential_boundary = sample_preconditions();
        missing_credential_boundary.credential_boundary.clear();
        assert_sync_error(
            missing_credential_boundary.validate(),
            RemoteDependencySyncError::MissingCredentialBoundary,
        )?;

        let mut missing_dependency_id = sample_preconditions();
        missing_dependency_id.dependencies[0].dependency_id.clear();
        assert_sync_error(
            missing_dependency_id.validate(),
            RemoteDependencySyncError::MissingDependencyId,
        )?;

        let mut missing_provenance_schema = sample_preconditions();
        missing_provenance_schema.dependencies[0]
            .typed_provenance_schema
            .clear();
        assert_sync_error(
            missing_provenance_schema.validate(),
            RemoteDependencySyncError::MissingTypedProvenanceSchema {
                dependency_id: "input.customers.csv".to_string(),
            },
        )?;

        let mut invalid_actual_fingerprint = sample_preconditions();
        invalid_actual_fingerprint.dependencies[0].availability =
            RemoteDependencyAvailability::Mismatched {
                actual: HashAddressedDependencyFingerprint::blake3(
                    "seaglass.pipeline-behavior.v1",
                    "",
                ),
            };
        assert_sync_error(
            invalid_actual_fingerprint.validate(),
            RemoteDependencySyncError::MissingHash {
                field: "dependency.actual_fingerprint",
            },
        )
    }

    fn sample_preconditions() -> RemoteDependencySyncPreconditions {
        RemoteDependencySyncPreconditions {
            schema_version: REMOTE_DEPENDENCY_SYNC_SCHEMA_VERSION,
            pipeline_fingerprint: fingerprint("pipeline-hash"),
            execution_options_fingerprint: fingerprint("execution-options-hash"),
            dependencies: vec![HashAddressedRemoteDependency {
                dependency_id: "input.customers.csv".to_string(),
                kind: RemoteDependencyKind::InputArtifact,
                fingerprint: fingerprint("input-hash"),
                typed_provenance_schema: "seaglass.typed-artifact-provenance.v1".to_string(),
                produced_by_node_id: None,
                required: true,
                availability: RemoteDependencyAvailability::Available,
            }],
            scheduler_capability: "future remote scheduler shell".to_string(),
            transport_capability: "future sync transport shell".to_string(),
            credential_boundary:
                "credentials stay shell-owned and redacted from precondition receipts".to_string(),
        }
    }

    fn fingerprint(hex: &str) -> HashAddressedDependencyFingerprint {
        HashAddressedDependencyFingerprint::blake3("seaglass.pipeline-behavior.v1", hex)
    }

    fn available_dependency(
        dependency_id: &str,
        kind: RemoteDependencyKind,
        hex: &str,
        produced_by_node_id: Option<&str>,
    ) -> HashAddressedRemoteDependency {
        HashAddressedRemoteDependency {
            dependency_id: dependency_id.to_string(),
            kind,
            fingerprint: fingerprint(hex),
            typed_provenance_schema: "seaglass.typed-artifact-provenance.v1".to_string(),
            produced_by_node_id: produced_by_node_id.map(str::to_string),
            required: true,
            availability: RemoteDependencyAvailability::Available,
        }
    }

    fn optional_cache_dependency() -> HashAddressedRemoteDependency {
        HashAddressedRemoteDependency {
            dependency_id: "cache.optional-warm-start".to_string(),
            kind: RemoteDependencyKind::CacheEntry,
            fingerprint: fingerprint("cache-hash"),
            typed_provenance_schema: "seaglass.typed-artifact-provenance.v1".to_string(),
            produced_by_node_id: Some("normalize".to_string()),
            required: false,
            availability: RemoteDependencyAvailability::Missing,
        }
    }

    fn assert_sync_error(
        result: Result<(), RemoteDependencySyncError>,
        expected: RemoteDependencySyncError,
    ) -> Result<(), String> {
        match result {
            Ok(()) => Err(format!("expected {expected}, got success")),
            Err(actual) if actual == expected => Ok(()),
            Err(actual) => Err(format!("expected {expected}, got {actual}")),
        }
    }
}
