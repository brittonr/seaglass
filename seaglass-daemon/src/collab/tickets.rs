//! Canonical BLAKE3-keyed-MAC minting and fail-closed verification for P2P share tickets.

const MAX_TICKET_ENVELOPE_BYTES: u32 = 65_536;
const MAX_TICKET_ID_LEN: usize = 128;
const MAX_TICKET_TTL_SECS: u64 = 2_592_000;

struct ByteCompare<'a> {
    expected: &'a [u8],
    actual: &'a [u8],
}

/// Mint a signed `sgt1.<base64>` share ticket using the canonical 2-round BLAKE3 keyed MAC.
pub fn mint_share_ticket(
    key: &[u8],
    request: super::ticketdto::MintTicketRequest,
) -> Result<(String, super::ticketdto::ShareTicketClaims), String> {
    if key.is_empty() {
        return Err("signing key must not be empty".to_string());
    }
    validate_ticket_id(&request.ticket_id)?;
    validate_ticket_id(&request.doc_id)?;
    if request.ttl_secs == 0 || request.ttl_secs > MAX_TICKET_TTL_SECS {
        return Err(format!("ttl_secs must be in 1..={MAX_TICKET_TTL_SECS}"));
    }
    let expires_epoch_secs = request
        .issued_epoch_secs
        .checked_add(request.ttl_secs)
        .ok_or_else(|| "ticket expiration timestamp overflowed".to_string())?;
    let claims = super::ticketdto::ShareTicketClaims {
        schema_version: super::ticketdto::SHARE_TICKET_SCHEMA_VERSION.to_string(),
        ticket_id: request.ticket_id,
        doc_id: request.doc_id,
        scope: request.scope,
        issued_epoch_secs: request.issued_epoch_secs,
        expires_epoch_secs,
        allowed_capabilities: request.scope.canonical_capabilities(),
    };
    let mac_b3_hex = compute_claims_mac_hex(key, &claims)?;
    let envelope = super::ticketdto::SignedShareTicketEnvelope {
        claims: claims.clone(),
        mac_b3_hex,
    };
    let encoded_json = serde_json::to_vec(&envelope)
        .map_err(|error| format!("ticket serialization failed: {error}"))?;
    let token = format!(
        "{}{}",
        super::ticketdto::SHARE_TICKET_PREFIX,
        crate::workbench::b64::encode_base64(&encoded_json)
    );
    debug_assert!(token.starts_with(super::ticketdto::SHARE_TICKET_PREFIX));
    debug_assert_eq!(envelope.mac_b3_hex.len(), 64);
    Ok((token, claims))
}

/// Verify a share ticket fail-closed for signature, expiry, revocation, and scope action.
pub fn verify_share_ticket(
    key: &[u8],
    revoked_ids: &std::collections::BTreeSet<String>,
    request: &super::ticketdto::VerifyTicketRequest,
) -> super::ticketdto::VerifyTicketDecision {
    if key.is_empty() {
        return deny("daemon signing key is unavailable");
    }
    let envelope = match decode_ticket_envelope(&request.ticket) {
        Ok(env) => env,
        Err(reason) => return deny(&reason),
    };
    if let Err(reason) = validate_claims_structure(&envelope.claims) {
        return deny(&reason);
    }
    let expected_mac = match compute_claims_mac_hex(key, &envelope.claims) {
        Ok(mac) => mac,
        Err(reason) => return deny(&reason),
    };
    let is_mac_valid = constant_time_eq(ByteCompare {
        expected: expected_mac.as_bytes(),
        actual: envelope.mac_b3_hex.as_bytes(),
    });
    if !is_mac_valid {
        return deny("ticket MAC verification failed");
    }
    if revoked_ids.contains(&envelope.claims.ticket_id) {
        return deny("ticket has been revoked");
    }
    if request.now_epoch_secs < envelope.claims.issued_epoch_secs {
        return deny("ticket is not yet valid");
    }
    if request.now_epoch_secs >= envelope.claims.expires_epoch_secs {
        return deny("ticket has expired");
    }
    if matches!(
        request.action,
        super::ticketdto::ShareTicketAction::HostConnector
    ) {
        return deny("host connector and filesystem reads are denied for share tickets");
    }
    if !envelope.claims.scope.allows_action(request.action) {
        return deny("ticket scope does not permit requested action");
    }
    debug_assert!(envelope.claims.expires_epoch_secs > request.now_epoch_secs);
    super::ticketdto::VerifyTicketDecision {
        allowed: true,
        reason: None,
        claims: Some(envelope.claims),
    }
}

fn decode_ticket_envelope(
    token: &str,
) -> Result<super::ticketdto::SignedShareTicketEnvelope, String> {
    let trimmed = token.trim();
    let Some(encoded) = trimmed.strip_prefix(super::ticketdto::SHARE_TICKET_PREFIX) else {
        return Err("ticket must begin with 'sgt1.' prefix".to_string());
    };
    let raw = crate::workbench::b64::decode_base64_strict(encoded, MAX_TICKET_ENVELOPE_BYTES)
        .map_err(|error| format!("invalid ticket base64: {error}"))?;
    serde_json::from_slice(&raw).map_err(|error| format!("invalid ticket JSON: {error}"))
}

fn validate_claims_structure(claims: &super::ticketdto::ShareTicketClaims) -> Result<(), String> {
    if claims.schema_version != super::ticketdto::SHARE_TICKET_SCHEMA_VERSION {
        return Err("unsupported share ticket schema_version".to_string());
    }
    validate_ticket_id(&claims.ticket_id)?;
    validate_ticket_id(&claims.doc_id)?;
    if claims.expires_epoch_secs <= claims.issued_epoch_secs {
        return Err("ticket expires_epoch_secs must exceed issued_epoch_secs".to_string());
    }
    if claims.allowed_capabilities != claims.scope.canonical_capabilities() {
        return Err("ticket capabilities do not match declared scope".to_string());
    }
    Ok(())
}

fn compute_claims_mac_hex(
    key: &[u8],
    claims: &super::ticketdto::ShareTicketClaims,
) -> Result<String, String> {
    let claims_json = serde_json::to_vec(claims)
        .map_err(|error| format!("canonical claims serialization failed: {error}"))?;
    let key_len =
        u32::try_from(key.len()).map_err(|_| "signing key exceeds u32 length bound".to_string())?;
    let key_len_le = key_len.to_le_bytes();

    let inner_prefix = b"seaglass.p2p-share-ticket.v1\0inner\0";
    let mut inner_buf = Vec::with_capacity(
        inner_prefix
            .len()
            .saturating_add(4)
            .saturating_add(key.len())
            .saturating_add(1)
            .saturating_add(claims_json.len()),
    );
    inner_buf.extend_from_slice(inner_prefix);
    inner_buf.extend_from_slice(&key_len_le);
    inner_buf.extend_from_slice(key);
    inner_buf.push(0);
    inner_buf.extend_from_slice(&claims_json);
    let inner_hex = seaglass_runtime::process_ports::process_port_blake3_hex(&inner_buf);

    let outer_prefix = b"seaglass.p2p-share-ticket.v1\0outer\0";
    let mut outer_buf = Vec::with_capacity(
        outer_prefix
            .len()
            .saturating_add(4)
            .saturating_add(key.len())
            .saturating_add(1)
            .saturating_add(inner_hex.len()),
    );
    outer_buf.extend_from_slice(outer_prefix);
    outer_buf.extend_from_slice(&key_len_le);
    outer_buf.extend_from_slice(key);
    outer_buf.push(0);
    outer_buf.extend_from_slice(inner_hex.as_bytes());
    let mac = seaglass_runtime::process_ports::process_port_blake3_hex(&outer_buf);
    debug_assert_eq!(mac.len(), 64);
    Ok(mac)
}

pub(crate) fn validate_ticket_id(value: &str) -> Result<(), String> {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_TICKET_ID_LEN {
        return Err(format!(
            "ticket identifier must be 1..={MAX_TICKET_ID_LEN} characters"
        ));
    }
    let is_valid = bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || matches!(*b, b'_' | b'-' | b'.'));
    if !is_valid {
        return Err("ticket identifier contains invalid characters".to_string());
    }
    debug_assert_ne!(value, "");
    Ok(())
}

fn constant_time_eq(cmp: ByteCompare<'_>) -> bool {
    if cmp.expected.len() != cmp.actual.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (&a, &b) in cmp.expected.iter().zip(cmp.actual.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

fn deny(reason: &str) -> super::ticketdto::VerifyTicketDecision {
    super::ticketdto::VerifyTicketDecision {
        allowed: false,
        reason: Some(reason.to_string()),
        claims: None,
    }
}
