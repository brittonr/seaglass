//! Unit tests for `seaglass-cli share` (3-scope tickets, expiry, revocation, tamper, fail-closed).

use super::model::{SignedTicketEnvelope, TicketAction, TicketScope, TICKET_PREFIX};
use super::{
    extract_mode, inspect_summary_text, run_inspect, run_mint, run_revoke, CommandMode,
    InspectArgs, MintArgs, RevokeArgs,
};

fn write_key(dir: &std::path::Path, bytes: &[u8]) -> std::path::PathBuf {
    let path = dir.join("share.key");
    std::fs::write(&path, bytes).expect("write key file");
    path
}

fn mint_args(
    key_file: &std::path::Path,
    doc_id: &str,
    scope: TicketScope,
    ttl_secs: u64,
    ticket_id: Option<&str>,
) -> MintArgs {
    MintArgs {
        scope,
        doc_id: doc_id.to_string(),
        ttl_secs,
        key_file: key_file.to_path_buf(),
        now_epoch: None,
        ticket_id: ticket_id.map(str::to_string),
        is_json: false,
    }
}

fn inspect_args(
    token: &str,
    key_file: &std::path::Path,
    revocation_file: Option<&std::path::Path>,
    action: Option<TicketAction>,
) -> InspectArgs {
    InspectArgs {
        token: token.to_string(),
        key_file: key_file.to_path_buf(),
        revocation_file: revocation_file.map(std::path::Path::to_path_buf),
        now_epoch: None,
        action,
        is_json: false,
    }
}

#[test]
fn mint_and_inspect_all_three_scopes_and_fail_closed_action_matrix() {
    let dir = tempfile::tempdir().expect("tempdir");
    let secret = b"super-secret-signing-key-32bytes!";
    let key_file = write_key(dir.path(), secret);
    let now = 1_700_000_000_u64;

    let cases = [
        (TicketScope::ReadOnlyDashboard, [true, false, false, false]),
        (TicketScope::InteractiveFilter, [true, true, false, false]),
        (TicketScope::CollaboratorEdit, [true, true, true, false]),
    ];
    let actions = [
        TicketAction::Read,
        TicketAction::Filter,
        TicketAction::Edit,
        TicketAction::HostConnector,
    ];

    for (scope, expected_matrix) in cases {
        let minted = run_mint(
            &mint_args(&key_file, "doc-sales-q4", scope, 3600, None),
            now,
        )
        .expect("mint ticket");
        assert!(minted.ticket.starts_with(TICKET_PREFIX));
        assert_eq!(minted.claims.scope, scope);
        assert_eq!(minted.claims.expires_epoch_secs, now + 3600);
        let secret_str = std::str::from_utf8(secret).expect("utf8 secret");
        let report_json = serde_json::to_string(&minted).expect("serialize minted");
        assert!(!minted.ticket.contains(secret_str));
        assert!(!report_json.contains(secret_str));

        for (action, expected_ok) in actions.into_iter().zip(expected_matrix) {
            let inspected = run_inspect(
                &inspect_args(&minted.ticket, &key_file, None, Some(action)),
                now + 60,
            )
            .expect("inspect ticket");
            assert_eq!(
                inspected.valid && inspected.action_allowed,
                expected_ok,
                "scope={scope:?} action={action:?} report={inspected:?}"
            );
            let rendered_text = inspect_summary_text(&inspected);
            assert!(!rendered_text.contains(secret_str));
            if !expected_ok {
                assert!(inspected.denial_reason.is_some());
            }
        }
    }
}

#[test]
fn expired_and_not_yet_valid_tickets_are_rejected_fail_closed() {
    let dir = tempfile::tempdir().expect("tempdir");
    let key_file = write_key(dir.path(), b"expiry-test-signing-key-0123456789");
    let now = 1_700_000_000_u64;
    let minted = run_mint(
        &mint_args(
            &key_file,
            "doc-exp",
            TicketScope::InteractiveFilter,
            300,
            Some("sgt-exp-1"),
        ),
        now,
    )
    .expect("mint ticket");

    let at_boundary = run_inspect(
        &inspect_args(&minted.ticket, &key_file, None, Some(TicketAction::Read)),
        now + 300,
    )
    .expect("inspect at exact expiry");
    assert!(!at_boundary.valid);
    assert!(at_boundary.expired);
    assert!(!at_boundary.action_allowed);

    let before_issued = run_inspect(
        &inspect_args(&minted.ticket, &key_file, None, Some(TicketAction::Read)),
        now - 1,
    )
    .expect("inspect before issued");
    assert!(!before_issued.valid);
    assert!(before_issued.expired);
}

#[test]
fn revoked_ticket_is_rejected_and_revocation_is_idempotent() {
    let dir = tempfile::tempdir().expect("tempdir");
    let key_file = write_key(dir.path(), b"revocation-test-signing-key-98765");
    let rev_file = dir.path().join("revocations.json");
    let now = 1_700_000_000_u64;
    let minted = run_mint(
        &mint_args(
            &key_file,
            "doc-rev",
            TicketScope::CollaboratorEdit,
            600,
            Some("sgt-rev-42"),
        ),
        now,
    )
    .expect("mint ticket");

    let revoke_args = RevokeArgs {
        ticket_id: "sgt-rev-42".to_string(),
        revocation_file: rev_file.clone(),
        is_json: false,
    };
    let rev1 = run_revoke(&revoke_args).expect("first revoke");
    assert_eq!(rev1.total_revoked, 1);
    let rev2 = run_revoke(&revoke_args).expect("idempotent revoke");
    assert_eq!(rev2.total_revoked, 1);

    let inspected = run_inspect(
        &inspect_args(
            &minted.ticket,
            &key_file,
            Some(&rev_file),
            Some(TicketAction::Read),
        ),
        now + 10,
    )
    .expect("inspect revoked");
    assert!(!inspected.valid);
    assert!(inspected.revoked);
    assert!(!inspected.action_allowed);
}

#[test]
fn tampered_signature_wrong_key_and_forged_capabilities_fail_closed() {
    let dir = tempfile::tempdir().expect("tempdir");
    let key_a = write_key(dir.path(), b"signing-key-alpha-0000000000000001");
    let key_b = dir.path().join("other.key");
    std::fs::write(&key_b, b"signing-key-bravo-0000000000000002").expect("write other key");
    let now = 1_700_000_000_u64;

    let minted = run_mint(
        &mint_args(
            &key_a,
            "doc-tamper",
            TicketScope::ReadOnlyDashboard,
            600,
            None,
        ),
        now,
    )
    .expect("mint");

    let wrong_key =
        run_inspect(&inspect_args(&minted.ticket, &key_b, None, None), now + 5).expect("inspect");
    assert!(!wrong_key.valid);
    assert!(wrong_key.claims.is_none());

    let payload_b64 = minted.ticket.strip_prefix(TICKET_PREFIX).expect("prefix");
    let raw = super::b64::decode_strict(payload_b64, 65_536).expect("decode");
    let mut env: SignedTicketEnvelope = serde_json::from_slice(&raw).expect("parse env");
    let flipped = if env.mac_b3_hex.starts_with('a') {
        'b'
    } else {
        'a'
    };
    env.mac_b3_hex.replace_range(0..1, &flipped.to_string());
    let tampered = format!(
        "{TICKET_PREFIX}{}",
        super::b64::encode_standard(&serde_json::to_vec(&env).expect("encode"))
    );
    let tampered_res =
        run_inspect(&inspect_args(&tampered, &key_a, None, None), now + 5).expect("inspect");
    assert!(!tampered_res.valid);

    let mut forged_claims = minted.claims.clone();
    forged_claims
        .allowed_capabilities
        .push("collaborator_edit".to_string());
    let forged_mac =
        super::ticket::compute_claims_mac(&forged_claims, b"signing-key-alpha-0000000000000001")
            .expect("mac");
    let forged_env = SignedTicketEnvelope {
        claims: forged_claims,
        mac_b3_hex: forged_mac,
    };
    let forged_tok = format!(
        "{TICKET_PREFIX}{}",
        super::b64::encode_standard(&serde_json::to_vec(&forged_env).expect("encode"))
    );
    let forged_res =
        run_inspect(&inspect_args(&forged_tok, &key_a, None, None), now + 5).expect("inspect");
    assert!(!forged_res.valid);
}

#[test]
fn cli_share_subcommands_parse_cleanly() {
    let app = crate::cli::app::create_cli_app();
    let matches = app
        .try_get_matches_from([
            "seaglass-cli",
            "share",
            "mint",
            "--scope",
            "interactive-filter",
            "--doc-id",
            "wb-1",
            "--ttl-secs",
            "900",
            "--key-file",
            "secret.key",
            "--now-epoch",
            "1700000000",
            "--json",
        ])
        .expect("parse share mint");
    let share_sub = matches.subcommand_matches("share").expect("share sub");
    match extract_mode(share_sub).expect("extract mint") {
        CommandMode::Mint(args) => {
            assert_eq!(args.scope, TicketScope::InteractiveFilter);
            assert_eq!(args.doc_id, "wb-1");
            assert_eq!(args.ttl_secs, 900);
            assert_eq!(args.now_epoch, Some(1_700_000_000));
            assert!(args.is_json);
        }
        other => panic!("expected Mint, got {other:?}"),
    }
}
