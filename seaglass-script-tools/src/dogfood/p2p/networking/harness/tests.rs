use super::*;

#[test]
fn parses_evidence_dir_from_flag_or_env() {
    let from_flag = parse_evidence_dir(
        "check",
        ["--evidence-dir".to_owned(), "dir".to_owned()],
        None::<std::path::PathBuf>,
    )
    .expect("flag evidence dir");
    assert_eq!(from_flag, std::path::PathBuf::from("dir"));

    let from_env = parse_evidence_dir(
        "check",
        Vec::<String>::new(),
        Some(std::path::PathBuf::from("env-dir")),
    )
    .expect("env evidence dir");
    assert_eq!(from_env, std::path::PathBuf::from("env-dir"));
}

#[test]
fn preserves_exit_contracts() {
    assert_eq!(
        exit_code_for_error(&Error::MissingEvidenceDir),
        std::process::ExitCode::from(127)
    );
    assert_eq!(
        exit_code_for_error(&Error::Usage {
            program: "check".to_owned()
        }),
        std::process::ExitCode::from(64)
    );
    assert_eq!(
        exit_code_for_error(&Error::SupportTarget),
        std::process::ExitCode::from(1)
    );
}

#[test]
fn validates_complete_evidence_bundle() {
    let temp = tempfile::tempdir().expect("tempdir");
    seed_repo(temp.path(), true);
    let evidence = temp.path().join("evidence");
    seed_evidence(&evidence, true);

    let check_result = check(temp.path(), &evidence).expect("valid evidence");

    assert_eq!(check_result.summary_path, evidence.join(SUMMARY_FILE));
    assert_eq!(
        success_line(&check_result.summary_path),
        format!(
            "dogfood p2p-networking harness ok: {}",
            evidence.join(SUMMARY_FILE).display()
        )
    );
}

#[test]
fn rejects_missing_evidence_artifact() {
    let temp = tempfile::tempdir().expect("tempdir");
    seed_repo(temp.path(), true);
    let evidence = temp.path().join("evidence");
    seed_evidence(&evidence, true);
    std::fs::remove_file(evidence.join(LOG_FILE)).expect("remove log");

    let error = check(temp.path(), &evidence).expect_err("missing log fails");

    assert!(matches!(error, Error::MissingArtifact { .. }));
}

#[test]
fn rejects_broad_support_boundary_drift() {
    let temp = tempfile::tempdir().expect("tempdir");
    seed_repo(temp.path(), false);
    let evidence = temp.path().join("evidence");
    seed_evidence(&evidence, true);

    let error = check(temp.path(), &evidence).expect_err("surface_document drift fails");

    assert!(matches!(error, Error::SupportTarget));
}

#[test]
fn rejects_summary_drift() {
    let temp = tempfile::tempdir().expect("tempdir");
    seed_repo(temp.path(), true);
    let evidence = temp.path().join("evidence");
    seed_evidence(&evidence, false);

    let error = check(temp.path(), &evidence).expect_err("summary drift fails");

    assert!(matches!(
        error,
        Error::SummaryFieldMismatch {
            field: "target_boundary",
            ..
        }
    ));
}

fn seed_repo(root: &std::path::Path, include_target: bool) {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    std::fs::create_dir_all(root.join("docs")).expect("docs dir");
    std::fs::write(
        root.join(READINESS_JSON),
        r#"{
              "topology_schema": {
                "required_fields": [
                  "topology_id", "status", "target_boundary", "connection_mode",
                  "transport_path", "relay_mode", "peer_discovery", "nat_traversal",
                  "distributed_execution", "artifact_paths"
                ],
                "unsupported_topologies": [
                  "relay-backed-public-peers", "nat-traversal-public-internet",
                  "public-peer-discovery", "distributed-execution"
                ]
              }
            }"#,
    )
    .expect("readiness json");
    let surface_document = if include_target {
        format!("supported bounded target: {TARGET_BOUNDARY}\n")
    } else {
        "supported bounded target: missing\n".to_owned()
    };
    std::fs::write(root.join(SUPPORTED_SURFACE_DOC), surface_document)
        .expect("surface_document doc");
}

fn seed_evidence(evidence: &std::path::Path, valid_target: bool) {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    std::fs::create_dir_all(evidence).expect("evidence dir");
    let target = if valid_target {
        TARGET_BOUNDARY
    } else {
        "relay-backed-public-peers"
    };
    std::fs::write(
        evidence.join(SUMMARY_FILE),
        format!(
            r#"{{
                  "profile": "p2p-networking",
                  "status": "pass",
                  "target_boundary": "{target}",
                  "connection_mode": "direct-no-relay-localhost",
                  "transport_path": "iroh-quic-agent-rpc-bidi-stream",
                  "relay_mode": "disabled",
                  "public_production": false,
                  "default_local": false,
                  "unlisted_p2p_modes_supported": false,
                  "positive": {{
                    "status": "pass",
                    "outcome": "ok",
                    "server_peer_id": "server",
                    "client_peer_id": "client",
                    "request_id": "req-1",
                    "reply_request_id": "req-1",
                    "server_direct_addr_count": 1,
                    "clean_shutdown": true
                  }},
                  "negative": {{
                    "malformed_unauthorized_rejection": {{
                      "status": "pass",
                      "rejected": true,
                      "client_reply_absent_or_closed": true,
                      "reported_prerequisite": "valid agent RPC JSON frame required"
                    }},
                    "disconnect_timeout_cleanup": {{
                      "status": "pass",
                      "clean_shutdown": true,
                      "stale_promotion_evidence": false
                    }}
                  }},
                  "artifacts": {{
                    "summary": "p2p-summary.json",
                    "transcript": "p2p-transcript.json",
                    "log": "p2p-harness.log"
                  }}
                }}"#
        ),
    )
    .expect("summary");
    std::fs::write(
        evidence.join(TRANSCRIPT_FILE),
        r#"{
              "positive": {},
              "malformed_unauthorized": {},
              "disconnect_timeout_cleanup": {}
            }"#,
    )
    .expect("transcript");
    std::fs::write(
        evidence.join(LOG_FILE),
        "positive:\nmalformed:\ndisconnect:\n",
    )
    .expect("log");
}
