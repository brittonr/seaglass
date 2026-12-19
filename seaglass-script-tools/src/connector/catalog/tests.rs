#[test]
fn accepts_complete() {
    let catalog = complete();

    let connectors = super::connectors(&catalog).expect("catalog valid");

    assert_eq!(connectors.len(), super::REQUIRED_CONNECTOR_IDS.len());
}

#[test]
fn rejects_missing_required() {
    let mut catalog = complete();
    catalog["connectors"] = serde_json::json!([]);

    let error = super::connectors(&catalog).expect_err("missing connector");

    assert!(error.contains("catalog missing connector entry"));
}

#[test]
fn rejects_missing_required_evidence_family() {
    let mut catalog = complete();
    let fixture_entry = &mut catalog["connectors"][0];
    fixture_entry["evidence"]
        .as_object_mut()
        .expect("evidence object")
        .remove("observability");

    let error = super::connectors(&catalog).expect_err("missing evidence family");

    assert!(error.contains("missing evidence families: observability"));
}

#[test]
fn rejects_premature_local_eligibility() {
    let mut catalog = complete();
    catalog["connectors"][0]["promotion_gate"]["eligible_for_promotion"] = serde_json::json!(true);

    let error = super::connectors(&catalog).expect_err("local eligibility overclaim");

    assert!(error.contains("must not mark eligible_for_promotion"));
}

#[test]
fn rejects_supported_without_eligibility() {
    let mut catalog = complete();
    catalog["connectors"][1]["promotion_gate"]["eligible_for_promotion"] = serde_json::json!(false);

    let error = super::connectors(&catalog).expect_err("support without eligibility");

    assert!(error.contains("requires eligible_for_promotion=true"));
}

#[derive(Clone, Copy)]
struct PromotionFlags {
    production_supported: bool,
    eligible_for_promotion: bool,
}

fn complete() -> super::JsonValue {
    serde_json::json!({
        "required_evidence_families": super::REQUIRED_EVIDENCE_FAMILIES
            .iter()
            .map(|id| serde_json::json!({"id": id, "required_for_supported": true}))
            .collect::<Vec<_>>(),
        "connectors": [
            fixture_entry(
                super::LOCAL_DUCKDB_CONNECTOR_ID,
                "local-only",
                PromotionFlags {
                    production_supported: false,
                    eligible_for_promotion: false,
                },
                "not-applicable-local-only-provider",
            ),
            fixture_entry(
                super::S3_CONNECTOR_ID,
                "supported",
                PromotionFlags {
                    production_supported: true,
                    eligible_for_promotion: true,
                },
                super::S3_SUPPORT_TRANSITION_CHANGE,
            ),
            fixture_entry(
                super::HTTP_WEBHOOK_CONNECTOR_ID,
                "supported",
                PromotionFlags {
                    production_supported: true,
                    eligible_for_promotion: true,
                },
                super::HTTP_WEBHOOK_SUPPORT_TRANSITION_CHANGE,
            ),
            fixture_entry(
                super::POSTGRES_CONNECTOR_ID,
                "supported",
                PromotionFlags {
                    production_supported: true,
                    eligible_for_promotion: true,
                },
                super::POSTGRES_SUPPORT_TRANSITION_CHANGE,
            ),
            fixture_entry(
                super::LOCAL_SQLITE_CONNECTOR_ID,
                "local-only",
                PromotionFlags {
                    production_supported: false,
                    eligible_for_promotion: false,
                },
                "not-applicable-local-only-provider",
            ),
            fixture_entry(
                super::MYSQL_CONNECTOR_ID,
                "experimental",
                PromotionFlags {
                    production_supported: false,
                    eligible_for_promotion: false,
                },
                "promote-mysql-database-to-production",
            ),
            fixture_entry(
                super::GCS_CONNECTOR_ID,
                "experimental",
                PromotionFlags {
                    production_supported: false,
                    eligible_for_promotion: false,
                },
                "promote-gcs-object-store-to-production",
            ),
            fixture_entry(
                super::AZURE_BLOB_CONNECTOR_ID,
                "experimental",
                PromotionFlags {
                    production_supported: false,
                    eligible_for_promotion: false,
                },
                "promote-azure-blob-object-store-to-production",
            ),
        ]
    })
}

fn fixture_entry(
    id: &str,
    support_status: impl AsRef<str>,
    flags: PromotionFlags,
    required_openspec: &str,
) -> super::JsonValue {
    serde_json::json!({
        "id": id,
        "support_status": support_status.as_ref(),
        "evidence": super::REQUIRED_EVIDENCE_FAMILIES
            .iter()
            .map(|family| ((*family).to_string(), serde_json::json!("present")))
            .collect::<super::JsonObject>(),
        "promotion_gate": {
            "production_supported": flags.production_supported,
            "eligible_for_promotion": flags.eligible_for_promotion,
            "required_openspec": required_openspec,
            "blocker_summary": "bounded support",
            "blockers": [],
            "evidence_artifacts": super::REQUIRED_EVIDENCE_FAMILIES
                .iter()
                .map(|family| ((*family).to_string(), serde_json::json!(["artifact"])))
                .collect::<super::JsonObject>()
        }
    })
}

/// A connector crate, the catalog ids it provides, whether each id has a live-smoke opt-in
/// env, and its display name in docs/connector-readiness-matrix.md.
struct ConnectorCrate {
    package: &'static str,
    ids: &'static [(&'static str, bool)],
    matrix_marker: Option<&'static str>,
}

const CONNECTOR_CRATES: &[ConnectorCrate] = &[
    ConnectorCrate {
        package: "seaglass-connector-local-file",
        ids: &[],
        matrix_marker: None,
    },
    ConnectorCrate {
        package: "seaglass-connector-duckdb",
        ids: &[(super::LOCAL_DUCKDB_CONNECTOR_ID, false)],
        matrix_marker: Some("Local DuckDB"),
    },
    ConnectorCrate {
        package: "seaglass-connector-sqlite",
        ids: &[(super::LOCAL_SQLITE_CONNECTOR_ID, false)],
        matrix_marker: Some("Local SQLite"),
    },
    ConnectorCrate {
        package: "seaglass-connector-mysql",
        ids: &[(super::MYSQL_CONNECTOR_ID, true)],
        matrix_marker: Some("MySQL/MariaDB database"),
    },
    ConnectorCrate {
        package: "seaglass-connector-s3",
        ids: &[
            (super::S3_CONNECTOR_ID, true),
            (super::GCS_CONNECTOR_ID, false),
            (super::AZURE_BLOB_CONNECTOR_ID, false),
        ],
        matrix_marker: Some("S3-compatible object store"),
    },
    ConnectorCrate {
        package: "seaglass-connector-postgres",
        ids: &[(super::POSTGRES_CONNECTOR_ID, true)],
        matrix_marker: Some("Postgres database"),
    },
    ConnectorCrate {
        package: "seaglass-connector-http-webhook",
        ids: &[(super::HTTP_WEBHOOK_CONNECTOR_ID, true)],
        matrix_marker: Some("HTTP/webhook"),
    },
];

const CONNECTOR_MEMBER_PREFIX: &str = "seaglass-connector-";
const NO_OPT_IN_ENV: &str = "none";

/// Top-level workspace members named `seaglass-connector-*` in the root Cargo.toml.
fn workspace_connector_members() -> Vec<String> {
    let manifest_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Cargo.toml");
    let manifest = std::fs::read_to_string(&manifest_path).expect("read root Cargo.toml");
    let members = manifest
        .split_once("members = [")
        .and_then(|(_, rest)| rest.split_once(']'))
        .map(|(members, _)| members)
        .expect("workspace members list");
    members
        .split(',')
        .map(|member| member.trim().trim_matches('"'))
        .filter(|member| member.starts_with(CONNECTOR_MEMBER_PREFIX))
        .map(str::to_string)
        .collect()
}

fn registration_gaps(package: &str) -> Vec<String> {
    let Some(connector) = CONNECTOR_CRATES
        .iter()
        .find(|entry| entry.package == package)
    else {
        return vec![format!(
            "{package}: missing from CONNECTOR_CRATES in connector/catalog/tests.rs (declare its catalog ids, then add them to REQUIRED_CONNECTOR_IDS, c/m14 readiness targets, c/m15 opt_in_env, e/m22 CONNECTOR_MATRIX_MARKERS, complete(), and boundary.rs OWNERS)"
        )];
    };
    let mut gaps = Vec::with_capacity(super::REQUIRED_CONNECTOR_IDS.len());
    if !crate::architecture::registry::connectors::boundary::OWNERS
        .iter()
        .any(|owner| owner.directory == package)
    {
        gaps.push(format!(
            "{package}: missing from architecture/registry/connectors/boundary.rs OWNERS"
        ));
    }
    if let Some(marker) = connector.matrix_marker {
        if !crate::connector_script_checks::CONNECTOR_MATRIX_MARKERS.contains(&marker) {
            gaps.push(format!(
                "{package}: `{marker}` missing from e/m22.rs CONNECTOR_MATRIX_MARKERS"
            ));
        }
    }
    let fixture = complete();
    for (id, has_live_smoke) in connector.ids {
        gaps.extend(id_gaps(package, id, *has_live_smoke, &fixture));
    }
    gaps
}

fn id_gaps(
    package: &str,
    id: &str,
    has_live_smoke: bool,
    fixture: &super::JsonValue,
) -> Vec<String> {
    let mut gaps = Vec::new();
    if !super::REQUIRED_CONNECTOR_IDS.contains(&id) {
        gaps.push(format!(
            "{package}/{id}: missing from REQUIRED_CONNECTOR_IDS in catalog/checks.rs"
        ));
    }
    if !crate::connector_script_checks::is_readiness_target(&serde_json::json!({ "id": id })) {
        gaps.push(format!(
            "{package}/{id}: missing from c/m14.rs is_readiness_target"
        ));
    }
    let opt_in = crate::connector_script_checks::opt_in_env(id);
    if has_live_smoke == (opt_in == NO_OPT_IN_ENV) {
        gaps.push(format!(
            "{package}/{id}: c/m15.rs opt_in_env returns `{opt_in}` but CONNECTOR_CRATES declares live smoke = {has_live_smoke}"
        ));
    }
    let in_fixture = fixture["connectors"]
        .as_array()
        .is_some_and(|entries| entries.iter().any(|entry| entry["id"] == id));
    if !in_fixture {
        gaps.push(format!(
            "{package}/{id}: missing from the complete() fixture in catalog/tests.rs"
        ));
    }
    gaps
}

#[test]
fn every_connector_crate_is_registered_in_every_connector_table() {
    let members = workspace_connector_members();
    assert!(
        !members.is_empty(),
        "no seaglass-connector-* workspace members found"
    );

    let gaps: Vec<String> = members
        .iter()
        .flat_map(|member| registration_gaps(member))
        .collect();

    assert!(
        gaps.is_empty(),
        "connector registration gaps:\n{}",
        gaps.join("\n")
    );
}

#[test]
fn connector_crate_table_has_no_stale_packages() {
    let members = workspace_connector_members();

    for connector in CONNECTOR_CRATES {
        assert!(
            members.iter().any(|member| member == connector.package),
            "{} is listed in CONNECTOR_CRATES but is not a workspace member",
            connector.package
        );
    }
}

#[test]
fn registration_gaps_name_the_missing_table() {
    let gaps = registration_gaps("seaglass-connector-new");

    assert_eq!(gaps.len(), 1);
    assert!(
        gaps[0].contains("missing from CONNECTOR_CRATES"),
        "{gaps:?}"
    );
    let new_id_gaps = id_gaps("seaglass-connector-new", "new-id", true, &complete());
    for table in [
        "REQUIRED_CONNECTOR_IDS",
        "is_readiness_target",
        "opt_in_env",
        "complete() fixture",
    ] {
        assert!(
            new_id_gaps.iter().any(|gap| gap.contains(table)),
            "{table}: {new_id_gaps:?}"
        );
    }
}
