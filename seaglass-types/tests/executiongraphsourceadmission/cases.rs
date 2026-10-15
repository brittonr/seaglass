use super::*;

const EXPECTED_MALFORMED_FIXTURE_COUNT: usize = 7;

// r[verify pipeline-execution.radicle-execution-graph-source.admission.scenario.accepted]
#[test]
fn exact_radicle_source_is_accepted() {
    assert!(validate_source(current_inputs()).is_empty());
}

// r[verify pipeline-execution.radicle-execution-graph-source.admission.scenario.rejected]
#[test]
fn malformed_or_mismatched_receipts_are_rejected() {
    let base = current_inputs();
    let fixtures = [
        "{".to_string(),
        replace_once(Replacement {
            source: base.receipt,
            old: EXPECTED_RID,
            new: "rad:zUnknownExecutionGraph",
        }),
        replace_once(Replacement {
            source: base.receipt,
            old: EXPECTED_REVISION,
            new: "0000000000000000000000000000000000000000",
        }),
        replace_once(Replacement {
            source: base.receipt,
            old: EXPECTED_ARCHIVE_BLAKE3,
            new: "invalid-archive-hash",
        }),
        replace_once(Replacement {
            source: base.receipt,
            old: EXPECTED_LICENSE,
            new: "LicenseRef-Unknown",
        }),
        replace_once(Replacement {
            source: base.receipt,
            old: EXPECTED_HTTPS_URL,
            new: "https://github.com/OnixResearch/execution-graph",
        }),
        replace_once(Replacement {
            source: base.receipt,
            old: "\"github_fallback_configured\": false",
            new: "\"github_fallback_configured\": true",
        }),
    ];

    assert_eq!(fixtures.len(), EXPECTED_MALFORMED_FIXTURE_COUNT);
    for fixture in fixtures {
        assert_eq!(
            validate_source(AdmissionInputs {
                receipt: &fixture,
                ..base
            }),
            std::collections::BTreeSet::from([ISSUE_RECEIPT])
        );
    }
}

// r[verify pipeline-execution.radicle-execution-graph-source.compatibility.scenario.differ]
// r[verify pipeline-execution.radicle-execution-graph-source.cutover.scenario.accepted]
#[test]
fn source_drift_fallbacks_and_duplicate_sources_are_rejected() {
    let base = current_inputs();
    let sibling_manifest = replace_once(Replacement {
        source: base.cargo,
        old: EXPECTED_CARGO_PIN,
        new: "seaglass-execution-graph = { path = \"../execution-graph\" }",
    });
    let floating_manifest = replace_once(Replacement {
        source: base.cargo,
        old: EXPECTED_REVISION,
        new: "main",
    });
    let wrong_lock = replace_once(Replacement {
        source: base.cargo_lock,
        old: EXPECTED_REVISION,
        new: "0000000000000000000000000000000000000000",
    });
    let wrong_flake = replace_once(Replacement {
        source: base.flake,
        old: EXPECTED_REVISION,
        new: "0000000000000000000000000000000000000000",
    });
    let wrong_flake_lock = replace_once(Replacement {
        source: base.flake_lock,
        old: EXPECTED_NAR_HASH,
        new: "sha256-invalid",
    });

    assert!(validate_source(AdmissionInputs {
        cargo: &sibling_manifest,
        ..base
    })
    .contains(ISSUE_MANIFEST));
    assert!(validate_source(AdmissionInputs {
        cargo: &floating_manifest,
        ..base
    })
    .contains(ISSUE_MANIFEST));
    assert!(validate_source(AdmissionInputs {
        cargo_lock: &wrong_lock,
        ..base
    })
    .contains(ISSUE_CARGO_LOCK));
    assert!(validate_source(AdmissionInputs {
        flake: &wrong_flake,
        ..base
    })
    .contains(ISSUE_FLAKE));
    assert!(validate_source(AdmissionInputs {
        flake_lock: &wrong_flake_lock,
        ..base
    })
    .contains(ISSUE_FLAKE_LOCK));
    assert_eq!(
        validate_source(AdmissionInputs {
            embedded_source_present: true,
            ..base
        }),
        std::collections::BTreeSet::from([ISSUE_DUPLICATE_SOURCE])
    );
}
