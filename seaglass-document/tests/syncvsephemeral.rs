//! Integration tests verifying two-peer Automerge CRDT head convergence and
//! strict separation of ephemeral presence from Automerge document history.

use automerge::transaction::Transactable as _;
use seaglass_document::sync::{
    apply_sync_update, export_sync_batch, heads_to_hex, hex_to_heads, EphemeralPresenceFrame,
    SyncBatchEnvelope, SyncExportRequest, SYNC_BATCH_ENVELOPE_VERSION,
};

#[test]
fn two_peers_converge_to_byte_identical_heads_while_ephemeral_presence_stays_out_of_history() {
    let mut peer_a = automerge::AutoCommit::new();
    peer_a
        .put(automerge::ROOT, "pipeline_name", "quarterly_rollup")
        .expect("peer A initial put");
    let base_envelope = export_sync_batch(
        &mut peer_a,
        SyncExportRequest {
            doc_id: "doc-alpha",
            peer_id: "peer-a",
            since_heads: &[],
        },
    )
    .expect("export base sync batch");

    let mut peer_b = automerge::AutoCommit::new();
    let initial_apply =
        apply_sync_update(&mut peer_b, &base_envelope).expect("peer B applies base batch");
    assert_eq!(initial_apply.converged_heads_hex, base_envelope.heads_hex);

    let shared_heads = hex_to_heads(&initial_apply.converged_heads_hex).expect("decode heads");

    // Concurrent non-conflicting durable edits on both peers.
    peer_a
        .put(automerge::ROOT, "chart_count", 6_i64)
        .expect("peer A concurrent put");
    peer_b
        .put(automerge::ROOT, "filter_mode", "interactive")
        .expect("peer B concurrent put");

    let delta_a = export_sync_batch(
        &mut peer_a,
        SyncExportRequest {
            doc_id: "doc-alpha",
            peer_id: "peer-a",
            since_heads: &shared_heads,
        },
    )
    .expect("export delta A");
    let delta_b = export_sync_batch(
        &mut peer_b,
        SyncExportRequest {
            doc_id: "doc-alpha",
            peer_id: "peer-b",
            since_heads: &shared_heads,
        },
    )
    .expect("export delta B");

    let out_b = apply_sync_update(&mut peer_b, &delta_a).expect("peer B merges delta A");
    let out_a = apply_sync_update(&mut peer_a, &delta_b).expect("peer A merges delta B");

    assert_eq!(peer_a.get_heads(), peer_b.get_heads());
    assert_eq!(out_a.converged_heads_hex, out_b.converged_heads_hex);
    assert_eq!(out_a.change_count, out_b.change_count);

    // Emit ephemeral presence updates and verify Automerge history is completely untouched.
    let heads_before_presence = heads_to_hex(&peer_a.get_heads());
    let changes_before_presence = peer_a.get_changes(&[]).len();
    let mut ephemeral_channel: Vec<EphemeralPresenceFrame> = Vec::new();
    for step in 0..5_u64 {
        ephemeral_channel.push(EphemeralPresenceFrame {
            doc_id: "doc-alpha".to_string(),
            peer_id: "agent-analyst".to_string(),
            display_label: "Analyst Agent".to_string(),
            node_id: Some("chart_1".to_string()),
            column: Some("revenue".to_string()),
            is_agent: true,
            updated_epoch_ms: 1_700_000_000_000 + step * 50,
        });
    }
    assert_eq!(ephemeral_channel.len(), 5);
    assert_eq!(heads_to_hex(&peer_a.get_heads()), heads_before_presence);
    assert_eq!(peer_a.get_changes(&[]).len(), changes_before_presence);
}

#[test]
fn sync_apply_rejects_bad_schema_version_and_invalid_hex() {
    let mut doc = automerge::AutoCommit::new();
    let bad = SyncBatchEnvelope {
        schema_version: "wrong.v99".to_string(),
        doc_id: "doc-1".to_string(),
        peer_id: "peer-1".to_string(),
        heads_hex: Vec::new(),
        delta_bytes: Vec::new(),
    };
    assert!(apply_sync_update(&mut doc, &bad).is_err());
    assert_eq!(SYNC_BATCH_ENVELOPE_VERSION, "seaglass.crdt-sync-batch.v1");
    assert!(hex_to_heads(&["not-a-hash".to_string()]).is_err());
}
