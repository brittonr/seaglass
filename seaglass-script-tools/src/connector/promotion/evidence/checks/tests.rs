use super::*;

#[test]
fn accepts_s3_complete_fixture() {
    let root = crate::connector_script_checks::repo_root();
    let fixture: serde_json::Value =
        serde_json::from_str(
            &read(root.join(
                "docs/fixtures/s3-production-promotion-corpus/complete-synthetic-redacted.json",
            ))
            .expect("fixture readable"),
        )
        .expect("fixture parses");

    assert_eq!(
        fixture::s3(&fixture).expect("checker should run"),
        S3Outcome::Accepted
    );
}

#[test]
fn rejects_s3_raw_secret_fixture() {
    let mut fixture = s3_minimal_fixture();
    fixture["authority_policy"] = serde_json::json!({"marker": "access_key=raw"});

    assert_eq!(
        fixture::s3(&fixture).expect("checker should run"),
        S3Outcome::Rejected {
            class: "raw-secret"
        }
    );
}

#[test]
fn accepts_all_corpus_manifests() {
    let root = crate::connector_script_checks::repo_root();

    corpus::s3(&root).expect("S3 corpus valid");
    corpus::http(&root).expect("HTTP corpus valid");
    corpus::postgres(&root).expect("Postgres corpus valid");
}

fn s3_minimal_fixture() -> serde_json::Value {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let artifacts = S3_REQUIRED_ARTIFACT_FAMILIES
        .iter()
        .map(|family| {
            (
                (*family).to_string(),
                serde_json::json!({
                    "family_id": family,
                    "captured_at": "2026-05-18T00:00:00Z",
                    "status": ACCEPTED_CLASS
                }),
            )
        })
        .collect::<serde_json::Map<_, _>>();
    serde_json::json!({
        "schema_version": S3_PROMOTION_SCHEMA,
        "connector_id": "s3-object-store",
        "target": {"revision": S3_PROMOTION_TARGET_REVISION, "environment": TARGET_ENVIRONMENT},
        "state": {"production_supported": false},
        "production_supported": false,
        "required_artifacts": artifacts
    })
}
