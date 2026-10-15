//! Narrow owner API for failure artifact behavior.
//!
//! This module is the selected artifact-family boundary for browser harness
//! diagnostics. It exposes artifact planning, failure bundles, and step records
//! without requiring callers to depend on unrelated browser, driver, live
//! connector, setup, session, or timing modules.
//!
//! Legacy `crate::artifacts` imports remain supported as a compatibility path.

pub use crate::artifacts::{
    plan_failure_bundle_artifacts, plan_failure_summary_artifact, plan_text_artifact,
    plan_text_artifact_from_facts, FailureArtifactManifest, FailureArtifactManifestError,
    FailureBundle, FailurePreflightContext, FailureRetryContext, FailureSelectorContext,
    FailureStorageContext, FailureSummaryContext, FailureSummaryFacts, PlannedFailureArtifact,
    StepRecord, TextArtifactFacts,
};
