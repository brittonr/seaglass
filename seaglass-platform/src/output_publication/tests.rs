// These tests cover every CLI output publication result before external effects.
// r[verify durable-publication.cli-output-publication.scenario.compatibility]
// r[verify durable-publication.cli-output-publication.scenario.export]
// r[verify durable-publication.cli-output-publication.scenario.interrupted]
// r[verify durable-publication.cli-output-publication.scenario.invalid]
// r[verify durable-publication.cli-output-publication.scenario.non-claim]
// r[verify durable-publication.cli-output-publication.scenario.receipt]

use super::*;

const ORIGINAL_BYTES: &[u8] = b"original";
const REPLACEMENT_BYTES: &[u8] = b"replacement";
#[cfg(any(target_os = "linux", target_os = "android"))]
const COLLISION_LEAF: &str = ".receipt.json.collision.tmp";

fn facts(class: OutputPublicationClass, payload_bytes: usize) -> OutputPublicationFacts<'static> {
    OutputPublicationFacts {
        destination_leaf: "output.json",
        payload_bytes,
        class,
        platform: OutputPublicationPlatform::LinuxLike,
    }
}

// r[verify durable-publication.cli-output-publication]
#[test]
fn planner_selects_distinct_receipt_and_export_permissions() {
    let receipt = plan_output_publication(facts(OutputPublicationClass::PrivateReceipt, 1))
        .expect("private receipt plan should pass");
    let export = plan_output_publication(facts(OutputPublicationClass::UserExport, 1))
        .expect("user export plan should pass");

    assert_eq!(receipt.final_mode, PRIVATE_RECEIPT_FILE_MODE);
    assert_eq!(export.final_mode, USER_EXPORT_FILE_MODE);
    assert_ne!(receipt.final_mode, export.final_mode);
    assert_eq!(receipt.replacement, OutputReplacementPolicy::Replace);
    assert_eq!(export.replacement, OutputReplacementPolicy::Replace);
}

#[test]
fn planner_accepts_empty_payload_at_the_named_boundaries() {
    let receipt = plan_output_publication(facts(OutputPublicationClass::PrivateReceipt, 0))
        .expect("empty private receipt should pass");
    let export = plan_output_publication(facts(
        OutputPublicationClass::UserExport,
        USER_EXPORT_MAXIMUM_PAYLOAD_BYTES,
    ))
    .expect("bounded export should pass");

    assert_eq!(receipt.payload_bytes, 0);
    assert_eq!(
        export.maximum_payload_bytes,
        USER_EXPORT_MAXIMUM_PAYLOAD_BYTES
    );
}

// r[verify durable-publication.cli-output-publication]
#[test]
fn planner_rejects_unsafe_leaf_oversized_payload_and_unsupported_platform() {
    let unsafe_leaf = OutputPublicationFacts {
        destination_leaf: "nested/output.json",
        ..facts(OutputPublicationClass::PrivateReceipt, 1)
    };
    let oversized = facts(
        OutputPublicationClass::PrivateReceipt,
        PRIVATE_RECEIPT_MAXIMUM_PAYLOAD_BYTES.saturating_add(1),
    );
    let unsupported = OutputPublicationFacts {
        platform: OutputPublicationPlatform::Unsupported,
        ..facts(OutputPublicationClass::UserExport, 1)
    };

    assert_eq!(
        plan_output_publication(unsafe_leaf),
        Err(OutputPublicationPlanError::InvalidDestinationLeaf)
    );
    assert!(matches!(
        plan_output_publication(oversized),
        Err(OutputPublicationPlanError::PayloadLimitExceeded { .. })
    ));
    assert_eq!(
        plan_output_publication(unsupported),
        Err(OutputPublicationPlanError::UnsupportedPlatform)
    );
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;

    std::fs::metadata(path)
        .expect("published metadata should be readable")
        .permissions()
        .mode()
        & 0o777
}

// r[verify durable-publication.cli-output-publication]
#[cfg(any(target_os = "linux", target_os = "android"))]
#[test]
fn shell_publishes_new_replacement_and_empty_outputs_with_exact_modes() {
    let directory = tempfile::tempdir().expect("temporary directory should exist");
    let receipt_path = directory.path().join("receipt.json");
    let export_path = directory.path().join("data.csv");
    std::fs::write(&receipt_path, ORIGINAL_BYTES).expect("seed receipt should write");

    let receipt = publish_output(
        &receipt_path,
        REPLACEMENT_BYTES,
        OutputPublicationClass::PrivateReceipt,
    )
    .expect("replacement receipt should commit");
    let export = publish_output(&export_path, b"", OutputPublicationClass::UserExport)
        .expect("empty export should commit");

    assert_eq!(
        std::fs::read(&receipt_path).expect("receipt should be readable"),
        REPLACEMENT_BYTES
    );
    assert_eq!(
        std::fs::read(&export_path).expect("export should be readable"),
        b""
    );
    assert_eq!(mode(&receipt_path), PRIVATE_RECEIPT_FILE_MODE);
    assert_eq!(mode(&export_path), USER_EXPORT_FILE_MODE);
    assert!(receipt.parent_synchronized);
    assert!(export.parent_synchronized);
}

#[cfg(any(target_os = "linux", target_os = "android"))]
#[derive(Debug)]
struct FixedNames;

#[cfg(any(target_os = "linux", target_os = "android"))]
impl durable_file_publication::shell::StageNameSource for FixedNames {
    fn next_stage_leaf(&mut self) -> String {
        COLLISION_LEAF.to_string()
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
#[test]
fn collision_exhaustion_preserves_the_existing_destination() {
    let directory = tempfile::tempdir().expect("temporary directory should exist");
    let destination = directory.path().join("receipt.json");
    std::fs::write(&destination, ORIGINAL_BYTES).expect("seed destination should write");
    std::fs::write(directory.path().join(COLLISION_LEAF), b"collision")
        .expect("collision stage should write");
    let plan = plan_output_publication(facts(
        OutputPublicationClass::PrivateReceipt,
        REPLACEMENT_BYTES.len(),
    ))
    .expect("fixture plan should pass");

    let error = publish_with_names(
        &destination,
        REPLACEMENT_BYTES,
        &OutputPublicationPlan {
            destination_leaf: "receipt.json".to_string(),
            ..plan
        },
        &mut FixedNames,
    )
    .expect_err("bounded collisions should fail");

    assert_eq!(error.commit_state, OutputCommitState::NotCommitted);
    assert_ne!(error.kind, std::io::ErrorKind::AlreadyExists);
    assert_eq!(
        std::fs::read(&destination).expect("original destination should remain"),
        ORIGINAL_BYTES
    );
}

#[cfg(any(target_os = "linux", target_os = "android"))]
struct DestinationCreatingNames<'a> {
    destination: &'a Path,
}

#[cfg(any(target_os = "linux", target_os = "android"))]
impl durable_file_publication::shell::StageNameSource for DestinationCreatingNames<'_> {
    fn next_stage_leaf(&mut self) -> String {
        std::fs::write(self.destination, ORIGINAL_BYTES)
            .expect("competing writer should create destination after planning");
        COLLISION_LEAF.to_string()
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
#[test]
fn new_export_preserves_a_destination_created_after_planning() {
    let directory = tempfile::tempdir().expect("temporary directory should exist");
    let destination = directory.path().join("output.json");
    let plan = plan_output_publication(facts(
        OutputPublicationClass::NewUserExport,
        REPLACEMENT_BYTES.len(),
    ))
    .expect("new export plan should pass");
    assert!(!destination.exists());

    let error = publish_with_names(
        &destination,
        REPLACEMENT_BYTES,
        &plan,
        &mut DestinationCreatingNames {
            destination: &destination,
        },
    )
    .expect_err("a destination created after planning must not be replaced");

    assert_eq!(error.commit_state, OutputCommitState::NotCommitted);
    assert_eq!(error.kind, std::io::ErrorKind::AlreadyExists);
    assert_eq!(
        std::fs::read(&destination).expect("competing writer's file should remain"),
        ORIGINAL_BYTES
    );
    assert!(!directory.path().join(COLLISION_LEAF).exists());
}

#[cfg(any(target_os = "linux", target_os = "android"))]
#[test]
fn destination_conflict_with_failed_cleanup_stays_an_io_failure() {
    use durable_file_publication::core::{CleanupDisposition, PublicationDisposition};

    let plan = plan_output_publication(facts(OutputPublicationClass::NewUserExport, 1))
        .expect("new export plan should pass");
    let error = map_disposition(
        PublicationDisposition::DestinationExists {
            cleanup: CleanupDisposition::Failed,
        },
        &plan,
    )
    .expect_err("failed stage cleanup must remain an I/O failure");

    assert_eq!(error.commit_state, OutputCommitState::NotCommitted);
    assert_ne!(error.kind, std::io::ErrorKind::AlreadyExists);
}

// r[verify durable-publication.cli-output-publication]
#[cfg(any(target_os = "linux", target_os = "android"))]
#[test]
fn every_precommit_failure_and_cleanup_failure_is_explicit() {
    use durable_file_publication::core::{
        CleanupDisposition, PrimaryFailure, PublicationDisposition,
    };

    let plan = plan_output_publication(facts(OutputPublicationClass::UserExport, 1))
        .expect("fixture plan should pass");
    let failures = [
        PrimaryFailure::NoReplaceUnsupported,
        PrimaryFailure::ParentSyncUnsupported,
        PrimaryFailure::StageCreate,
        PrimaryFailure::CollisionExhausted,
        PrimaryFailure::PayloadWrite,
        PrimaryFailure::PermissionApply,
        PrimaryFailure::PayloadSync,
        PrimaryFailure::Rename,
    ];

    for failure in failures {
        let error = map_disposition(
            PublicationDisposition::NotCommitted {
                failure,
                cleanup: CleanupDisposition::Failed,
            },
            &plan,
        )
        .expect_err("precommit failure should fail closed");
        assert_eq!(error.commit_state, OutputCommitState::NotCommitted);
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
#[test]
fn committed_without_parent_sync_reports_unknown_durability() {
    use durable_file_publication::core::PublicationDisposition;

    let plan = plan_output_publication(facts(OutputPublicationClass::PrivateReceipt, 1))
        .expect("fixture plan should pass");
    for disposition in [
        PublicationDisposition::CommittedDurabilityUnknown,
        PublicationDisposition::CommittedVisibilityOnly,
    ] {
        let error =
            map_disposition(disposition, &plan).expect_err("required durability must fail closed");
        assert_eq!(
            error.commit_state,
            OutputCommitState::CommittedDurabilityUnknown
        );
    }
}

#[test]
fn shell_rejects_a_destination_without_a_leaf_before_mutation() {
    let result = publish_output(
        Path::new("/"),
        REPLACEMENT_BYTES,
        OutputPublicationClass::UserExport,
    );

    let error = result.expect_err("root destination should be rejected");
    assert_eq!(error.commit_state, OutputCommitState::NotCommitted);
}
