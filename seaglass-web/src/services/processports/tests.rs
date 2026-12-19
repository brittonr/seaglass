//! Unit tests for Web Studio daemon process-ports client DTOs and mappings.

use super::client::{
    build_endpoint_url, decode_catalog_response, decode_discover_response, decode_preview_response,
    decode_reload_response, DaemonProcessPortClientError, DEFAULT_DAEMON_BASE_URL,
};
use super::mapping::{
    map_daemon_catalog_to_studio, map_daemon_discover_to_attestation_summary,
    map_daemon_preview_telemetry, map_daemon_preview_to_studio, map_daemon_reload_to_studio,
};

#[test]
fn build_endpoint_url_normalizes_slashes_and_rejects_non_http() {
    let url = build_endpoint_url("http://127.0.0.1:8081/", "/process-ports")
        .expect("http URL should succeed");
    assert_eq!(url, "http://127.0.0.1:8081/process-ports");

    let https = build_endpoint_url("https://studio.local", "preview")
        .expect("https URL without leading slash should succeed");
    assert_eq!(https, "https://studio.local/preview");

    let err = build_endpoint_url("file:///etc/passwd", "/process-ports")
        .expect_err("non-http scheme must fail closed");
    assert!(matches!(
        err,
        DaemonProcessPortClientError::InvalidUrl { .. }
    ));
    assert!(DEFAULT_DAEMON_BASE_URL.starts_with("http://"));
}

#[test]
fn decode_and_map_catalog_preserves_attestation_and_columns() {
    let payload = r#"{
        "attached": true,
        "provider_count": 1,
        "providers": [{
            "name": "ledger-port",
            "version": "1.2.0",
            "display_name": "Ledger Port",
            "description": "Typed tabular provider",
            "capabilities": ["source_read"],
            "executable_blake3": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "attestation_pinned": true,
            "source_endpoints": [{
                "name": "export_entries",
                "mode": "source",
                "display_name": "Export Entries",
                "description": "Read entries",
                "capabilities": ["source_read"],
                "columns": [{"name": "entry_id", "data_type": "utf8", "nullable": false}],
                "parameter_names": ["as_of"]
            }]
        }]
    }"#;
    let catalog = decode_catalog_response(payload).expect("catalog JSON should decode");
    let mapped = map_daemon_catalog_to_studio(&catalog);
    assert_eq!(mapped.len(), 1);
    assert!(mapped[0].attestation_pinned);
    assert_eq!(mapped[0].digest_prefix(), Some("aaaaaaaaaaaa"));
    assert_eq!(mapped[0].source_endpoints[0].columns[0].name, "entry_id");
}

#[test]
fn decode_and_map_preview_preserves_diagnostics_and_provenance_edges() {
    let payload = r#"{
        "columns": [{"name": "normalized_total", "data_type": "float"}],
        "rows": [{"normalized_total": 12.5}],
        "total_row_count": 1,
        "truncated": false,
        "dry_run": true,
        "diagnostics": [{
            "provider": "ledger-port",
            "operation": "normalize",
            "phase": "transform",
            "severity": "warning",
            "code": "ROUNDED",
            "message": "Rounded total",
            "row_index": 0,
            "column": "normalized_total",
            "rule_id": "R-01",
            "fix_hint": "Keep 2 decimal places"
        }],
        "provenance_edges": [{
            "source_column": "raw_total",
            "target_column": "normalized_total",
            "derivation_op": "scale_and_round",
            "rule_id": "R-01"
        }],
        "validation_passed": true,
        "validation_error_count": 0
    }"#;
    let preview = decode_preview_response(payload).expect("preview JSON should decode");
    let mapped = map_daemon_preview_to_studio(&preview);
    assert_eq!(mapped.rows.len(), 1);
    assert_eq!(
        mapped.rows[0]
            .cells
            .get("normalized_total")
            .map(String::as_str),
        Some("12.5")
    );
    assert_eq!(mapped.diagnostics.len(), 1);
    assert_eq!(mapped.diagnostics[0].rule_id.as_deref(), Some("R-01"));
    assert_eq!(mapped.provenance_edges.len(), 1);
    assert_eq!(mapped.provenance_edges[0].source_column, "raw_total");
    assert_eq!(mapped.provenance_edges[0].target_column, "normalized_total");
    assert!(map_daemon_preview_telemetry(&preview).is_none());
}

#[test]
fn decode_and_map_discover_reload_and_streaming_telemetry() {
    let discover_json = r#"{
        "discovered_count": 3,
        "pinned_match_count": 2,
        "pinned_drift_count": 1,
        "unpinned_count": 0,
        "missing_binary_count": 0,
        "entries": [{
            "config_path": "/etc/seaglass/ports/ledger.process-port.json",
            "provider_names": ["ledger-port"],
            "executable_blake3_pinned": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "executable_blake3_live": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "attestation_status": "pinned_match"
        }]
    }"#;
    let discovered = decode_discover_response(discover_json).expect("discover JSON should decode");
    let summary = map_daemon_discover_to_attestation_summary(&discovered);
    assert_eq!(summary.discovered_count, 3);
    assert_eq!(summary.pinned_match_count, 2);
    assert_eq!(summary.pinned_drift_count, 1);

    let reload_json = r#"{
        "reloaded_count": 1,
        "providers": [{
            "name": "ledger-port",
            "version": "2.0.0",
            "display_name": "Ledger Port",
            "description": "Reloaded provider",
            "capabilities": ["source_read"],
            "executable_blake3": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            "attestation_pinned": true
        }],
        "pinned_count": 1,
        "drifted_count": 0
    }"#;
    let reloaded = decode_reload_response(reload_json).expect("reload JSON should decode");
    let (providers, reload_summary) = map_daemon_reload_to_studio(&reloaded);
    assert_eq!(providers.len(), 1);
    assert_eq!(providers[0].version, "2.0.0");
    assert_eq!(reload_summary.reloaded_count, 1);
    assert_eq!(reload_summary.pinned_match_count, 1);

    let preview_json = r#"{
        "columns": [],
        "rows": [],
        "total_row_count": 10,
        "truncated": false,
        "dry_run": true,
        "validation_passed": true,
        "validation_error_count": 0,
        "batches_processed": 4,
        "handoff_transport": "memfd_sealed",
        "projected_columns_count": 3
    }"#;
    let preview = decode_preview_response(preview_json).expect("preview telemetry should decode");
    let telemetry = map_daemon_preview_telemetry(&preview).expect("telemetry should be present");
    assert_eq!(telemetry.batches_processed, Some(4));
    assert_eq!(telemetry.handoff_transport.as_deref(), Some("memfd_sealed"));
    assert_eq!(telemetry.projected_columns_count, Some(3));
}
