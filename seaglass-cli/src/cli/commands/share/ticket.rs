//! Pure-core signing, MAC computation, and fail-closed verification for P2P tickets.

pub use super::model::{
    constant_time_eq_hex, validate_identifier, validate_key_bytes, HexCompare, InspectReport,
    MintTicketParams, SignedTicketEnvelope, TicketAction, TicketClaims, TicketScope, MAX_TTL_SECS,
    TICKET_PREFIX, TICKET_SCHEMA_VERSION,
};

const BLAKE3_HEX_LEN: usize = 64;

struct KeyedRoundInput<'a> {
    domain: &'a [u8],
    key_len_le: &'a [u8; 4],
    key: &'a [u8],
    body: &'a [u8],
}

struct DenialDetails<'a> {
    checked_action: Option<TicketAction>,
    reason: &'a str,
    claims: Option<TicketClaims>,
    is_expired: bool,
    is_revoked: bool,
}

struct DeriveIdInput<'a> {
    doc_id: &'a str,
    scope: TicketScope,
    issued_epoch_secs: u64,
    expires_epoch_secs: u64,
    key: &'a [u8],
}

/// Functional core: mint a canonical `sgt1.<base64>` signed ticket.
pub fn mint(params: &MintTicketParams<'_>) -> Result<(String, TicketClaims), String> {
    validate_key_bytes(params.key)?;
    let doc_id = validate_identifier(params.doc_id)?;
    if params.ttl_secs == 0 || params.ttl_secs > MAX_TTL_SECS {
        return Err(format!("ttl_secs must be in 1..={MAX_TTL_SECS}"));
    }
    let expires_epoch_secs = params
        .now_epoch_secs
        .checked_add(params.ttl_secs)
        .ok_or_else(|| "expires_epoch_secs overflowed u64".to_string())?;
    let ticket_id = match params.ticket_id {
        Some(explicit) => validate_identifier(explicit)?,
        None => derive_id(&DeriveIdInput {
            doc_id: &doc_id,
            scope: params.scope,
            issued_epoch_secs: params.now_epoch_secs,
            expires_epoch_secs,
            key: params.key,
        })?,
    };
    let claims = TicketClaims {
        schema_version: TICKET_SCHEMA_VERSION.to_string(),
        ticket_id,
        doc_id,
        scope: params.scope,
        issued_epoch_secs: params.now_epoch_secs,
        expires_epoch_secs,
        allowed_capabilities: params.scope.allowed_capabilities(),
    };
    let mac_b3_hex = compute_claims_mac(&claims, params.key)?;
    let envelope = SignedTicketEnvelope {
        claims: claims.clone(),
        mac_b3_hex,
    };
    let encoded_json =
        serde_json::to_vec(&envelope).map_err(|err| format!("JSON encoding failed: {err}"))?;
    let token = format!(
        "{TICKET_PREFIX}{}",
        super::b64::encode_standard(&encoded_json)
    );
    debug_assert!(token.starts_with(TICKET_PREFIX));
    debug_assert!(claims.expires_epoch_secs > claims.issued_epoch_secs);
    Ok((token, claims))
}

/// Functional core: verify signature, schema, expiry, revocation, and action fail-closed.
pub fn verify_and_inspect(
    token: &str,
    key: &[u8],
    revoked_ids: &std::collections::BTreeSet<String>,
    now_epoch_secs: u64,
    action: Option<TicketAction>,
) -> Result<InspectReport, String> {
    validate_key_bytes(key)?;
    debug_assert_ne!(TICKET_SCHEMA_VERSION, "");
    let Some(b64_payload) = token.trim().strip_prefix(TICKET_PREFIX) else {
        return Ok(deny_unverified(action, "ticket must start with 'sgt1.'"));
    };
    let raw_json = match super::b64::decode_strict(b64_payload, super::b64::MAX_DECODED_BYTES) {
        Ok(bytes) => bytes,
        Err(reason) => return Ok(deny_unverified(action, &reason)),
    };
    let envelope: SignedTicketEnvelope = match serde_json::from_slice(&raw_json) {
        Ok(env) => env,
        Err(_) => return Ok(deny_unverified(action, "malformed ticket JSON envelope")),
    };
    if let Err(reason) = validate_claims_structure(&envelope.claims) {
        return Ok(deny_unverified(action, &reason));
    }
    let expected_mac = compute_claims_mac(&envelope.claims, key)?;
    if !constant_time_eq_hex(HexCompare {
        expected: &expected_mac,
        actual: &envelope.mac_b3_hex,
    }) {
        return Ok(deny_unverified(action, "invalid ticket signature"));
    }
    debug_assert_eq!(expected_mac.len(), BLAKE3_HEX_LEN);
    evaluate_verified_claims(envelope.claims, revoked_ids, now_epoch_secs, action)
}

fn evaluate_verified_claims(
    claims: TicketClaims,
    revoked_ids: &std::collections::BTreeSet<String>,
    now_epoch_secs: u64,
    action: Option<TicketAction>,
) -> Result<InspectReport, String> {
    debug_assert_eq!(claims.schema_version, TICKET_SCHEMA_VERSION);
    if revoked_ids.contains(&claims.ticket_id) {
        return Ok(denied_report(DenialDetails {
            checked_action: action,
            reason: "ticket has been revoked",
            claims: Some(claims),
            is_expired: false,
            is_revoked: true,
        }));
    }
    if now_epoch_secs < claims.issued_epoch_secs {
        return Ok(denied_report(DenialDetails {
            checked_action: action,
            reason: "ticket is not yet valid (issued_epoch_secs > now)",
            claims: Some(claims),
            is_expired: true,
            is_revoked: false,
        }));
    }
    if now_epoch_secs >= claims.expires_epoch_secs {
        return Ok(denied_report(DenialDetails {
            checked_action: action,
            reason: "ticket has expired",
            claims: Some(claims),
            is_expired: true,
            is_revoked: false,
        }));
    }
    if let Some(requested_action) = action {
        if !claims.scope.permits_action(requested_action) {
            let reason = if requested_action == TicketAction::HostConnector {
                "host_connector access is unconditionally denied for all ticket scopes".to_string()
            } else {
                format!(
                    "action '{}' is denied for scope '{}'",
                    requested_action.as_str(),
                    claims.scope.as_str()
                )
            };
            return Ok(denied_report(DenialDetails {
                checked_action: action,
                reason: &reason,
                claims: Some(claims),
                is_expired: false,
                is_revoked: false,
            }));
        }
    }
    debug_assert!(
        now_epoch_secs >= claims.issued_epoch_secs && now_epoch_secs < claims.expires_epoch_secs
    );
    Ok(InspectReport {
        schema_version: TICKET_SCHEMA_VERSION.to_string(),
        valid: true,
        expired: false,
        revoked: false,
        action_allowed: true,
        checked_action: action,
        denial_reason: None,
        claims: Some(claims),
    })
}

fn validate_claims_structure(claims: &TicketClaims) -> Result<(), String> {
    if claims.schema_version != TICKET_SCHEMA_VERSION {
        return Err("unsupported ticket schema_version".to_string());
    }
    validate_identifier(&claims.ticket_id)?;
    validate_identifier(&claims.doc_id)?;
    if claims.expires_epoch_secs <= claims.issued_epoch_secs {
        return Err("ticket expires_epoch_secs must be greater than issued_epoch_secs".to_string());
    }
    if claims.allowed_capabilities != claims.scope.allowed_capabilities() {
        return Err("ticket allowed_capabilities do not match scope".to_string());
    }
    Ok(())
}

/// Compute the 2-round keyed BLAKE3 MAC matching `seaglass-daemon` 1:1.
pub fn compute_claims_mac(claims: &TicketClaims, key: &[u8]) -> Result<String, String> {
    debug_assert_ne!(key.len(), 0);
    let claims_json =
        serde_json::to_vec(claims).map_err(|err| format!("claims JSON encoding failed: {err}"))?;
    let key_len =
        u32::try_from(key.len()).map_err(|_| "signing key exceeds u32 length".to_string())?;
    let key_len_le = key_len.to_le_bytes();
    let inner_hex = keyed_b3_round(KeyedRoundInput {
        domain: b"seaglass.p2p-share-ticket.v1\0inner\0",
        key_len_le: &key_len_le,
        key,
        body: &claims_json,
    });
    let outer_hex = keyed_b3_round(KeyedRoundInput {
        domain: b"seaglass.p2p-share-ticket.v1\0outer\0",
        key_len_le: &key_len_le,
        key,
        body: inner_hex.as_bytes(),
    });
    debug_assert_eq!(outer_hex.len(), BLAKE3_HEX_LEN);
    Ok(outer_hex)
}

fn keyed_b3_round(input: KeyedRoundInput<'_>) -> String {
    let cap = input
        .domain
        .len()
        .saturating_add(input.key_len_le.len())
        .saturating_add(input.key.len())
        .saturating_add(1)
        .saturating_add(input.body.len());
    let mut buf = Vec::with_capacity(cap);
    buf.extend_from_slice(input.domain);
    buf.extend_from_slice(input.key_len_le);
    buf.extend_from_slice(input.key);
    buf.push(0);
    buf.extend_from_slice(input.body);
    seaglass_runtime::process_ports::process_port_blake3_hex(&buf)
}

fn derive_id(input: &DeriveIdInput<'_>) -> Result<String, String> {
    let key_len =
        u32::try_from(input.key.len()).map_err(|_| "signing key exceeds u32 length".to_string())?;
    let key_len_le = key_len.to_le_bytes();
    let body = format!(
        "{}\0{}\0{}\0{}",
        input.doc_id,
        input.scope.as_str(),
        input.issued_epoch_secs,
        input.expires_epoch_secs
    );
    let digest = keyed_b3_round(KeyedRoundInput {
        domain: b"seaglass.p2p-share-ticket.v1\0ticket-id\0",
        key_len_le: &key_len_le,
        key: input.key,
        body: body.as_bytes(),
    });
    Ok(format!("sgt-{}", &digest[..24.min(digest.len())]))
}

fn denied_report(details: DenialDetails<'_>) -> InspectReport {
    InspectReport {
        schema_version: TICKET_SCHEMA_VERSION.to_string(),
        valid: false,
        expired: details.is_expired,
        revoked: details.is_revoked,
        action_allowed: false,
        checked_action: details.checked_action,
        denial_reason: Some(details.reason.to_string()),
        claims: details.claims,
    }
}

fn deny_unverified(checked_action: Option<TicketAction>, reason: &str) -> InspectReport {
    denied_report(DenialDetails {
        checked_action,
        reason,
        claims: None,
        is_expired: false,
        is_revoked: false,
    })
}
