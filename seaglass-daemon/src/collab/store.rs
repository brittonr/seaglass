//! In-memory multiplayer hub for share tickets, durable P2P sync, and ephemeral presence.

const MAX_SYNC_DELTA_BYTES: u32 = 16_777_216;
const MAX_PRESENCE_PEERS_PER_DOC: usize = 64;
const MAX_SYNC_DOCS: usize = 128;

#[derive(Debug, Default, Clone)]
struct DurableDocSyncState {
    heads_hex: std::collections::BTreeSet<String>,
    deltas: Vec<Vec<u8>>,
}

/// Thread-safe collaboration state held inside `AppState`.
///
/// Ephemeral presence (`presence_by_doc`) is strictly separate from durable
/// CRDT sync state (`sync_docs`) so presence updates never mutate sync heads.
#[derive(Debug)]
pub struct MultiplayerHub {
    signing_key: Vec<u8>,
    ticket_seq: u64,
    issued_tickets: std::collections::BTreeMap<String, super::ticketdto::ShareTicketClaims>,
    revoked_tickets: std::collections::BTreeSet<String>,
    sync_docs: std::collections::BTreeMap<String, DurableDocSyncState>,
    presence_by_doc: std::collections::BTreeMap<
        String,
        std::collections::BTreeMap<String, super::hubdto::PresenceCursorDto>,
    >,
}

impl MultiplayerHub {
    /// Construct a hub whose signing key is deterministically derived from the daemon `node_id`.
    pub fn for_node(node_id: &str) -> Self {
        let material = format!("seaglass.daemon.share-key.v1\0{node_id}");
        let key_hex = seaglass_runtime::process_ports::process_port_blake3_hex(material.as_bytes());
        Self::with_signing_key(key_hex.into_bytes())
    }

    /// Construct a hub with an explicit signing key (never echoed in responses).
    pub fn with_signing_key(signing_key: Vec<u8>) -> Self {
        debug_assert_ne!(signing_key.len(), 0);
        Self {
            signing_key,
            ticket_seq: 0,
            issued_tickets: std::collections::BTreeMap::new(),
            revoked_tickets: std::collections::BTreeSet::new(),
            sync_docs: std::collections::BTreeMap::new(),
            presence_by_doc: std::collections::BTreeMap::new(),
        }
    }

    /// Mint and record a new signed share ticket.
    pub fn mint_ticket(
        &mut self,
        request: super::hubdto::TicketMintHttpRequest,
        now_epoch_secs: u64,
    ) -> Result<super::hubdto::TicketMintHttpResponse, String> {
        let issued_epoch_secs = request.now_epoch_secs.unwrap_or(now_epoch_secs);
        self.ticket_seq = self.ticket_seq.saturating_add(1);
        let ticket_id = match request.ticket_id {
            Some(id) => id,
            None => format!("tkt_{:016x}", self.ticket_seq),
        };
        let (ticket, claims) = super::tickets::mint_share_ticket(
            &self.signing_key,
            super::ticketdto::MintTicketRequest {
                ticket_id: ticket_id.clone(),
                doc_id: request.doc_id,
                scope: request.scope,
                issued_epoch_secs,
                ttl_secs: request.ttl_secs,
            },
        )?;
        self.issued_tickets.insert(ticket_id, claims.clone());
        Ok(super::hubdto::TicketMintHttpResponse {
            ticket,
            claims,
            revoked: false,
        })
    }

    /// List all minted tickets with their current revocation status.
    pub fn list_tickets(&self) -> super::hubdto::TicketListResponse {
        let tickets = self
            .issued_tickets
            .values()
            .map(|claims| super::hubdto::TicketListItem {
                revoked: self.revoked_tickets.contains(&claims.ticket_id),
                claims: claims.clone(),
            })
            .collect();
        super::hubdto::TicketListResponse { tickets }
    }

    /// Revoke a ticket ID fail-closed (idempotent; unknown IDs are also added to the deny list).
    pub fn revoke_ticket(
        &mut self,
        ticket_id: String,
    ) -> Result<super::hubdto::TicketRevokeResponse, String> {
        let trimmed = ticket_id.trim();
        if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
            return Err("ticket_id must be non-empty printable text".to_string());
        }
        self.revoked_tickets.insert(trimmed.to_string());
        Ok(super::hubdto::TicketRevokeResponse {
            ticket_id: trimmed.to_string(),
            revoked: true,
        })
    }

    /// Verify a ticket against the hub's signing key and revocation list.
    pub fn verify_ticket(
        &self,
        request: &super::hubdto::TicketVerifyHttpRequest,
        default_now_epoch_secs: u64,
    ) -> super::ticketdto::VerifyTicketDecision {
        super::tickets::verify_share_ticket(
            &self.signing_key,
            &self.revoked_tickets,
            &super::ticketdto::VerifyTicketRequest {
                ticket: request.ticket.clone(),
                action: request.action,
                now_epoch_secs: request.now_epoch_secs.unwrap_or(default_now_epoch_secs),
            },
        )
    }

    /// Exchange durable CRDT heads/deltas for a document, enforcing share ticket scope when provided.
    pub fn apply_sync(
        &mut self,
        request: super::hubdto::PeerSyncRequest,
        default_now_epoch_secs: u64,
    ) -> Result<super::hubdto::PeerSyncResponse, crate::errors::DaemonError> {
        self.authorize_sync_ticket(&request, default_now_epoch_secs)?;
        let doc_id = request.doc_id.trim();
        let peer_id = request.peer_id.trim();
        if doc_id.is_empty() || peer_id.is_empty() {
            return Err(crate::errors::DaemonError::DataParsing(
                "doc_id and peer_id must not be empty".to_string(),
            ));
        }
        if !self.sync_docs.contains_key(doc_id) && self.sync_docs.len() >= MAX_SYNC_DOCS {
            return Err(crate::errors::DaemonError::DataParsing(format!(
                "sync document limit ({MAX_SYNC_DOCS}) reached"
            )));
        }
        let state = self.sync_docs.entry(doc_id.to_string()).or_default();
        for head in request.heads_hex {
            let trimmed = head.trim();
            if !trimmed.is_empty() {
                state.heads_hex.insert(trimmed.to_string());
            }
        }
        if let Some(delta_b64) = request.delta_base64.as_deref() {
            if !delta_b64.trim().is_empty() {
                let decoded =
                    crate::workbench::b64::decode_base64_strict(delta_b64, MAX_SYNC_DELTA_BYTES)
                        .map_err(crate::workbench::httphelp::payload_error_to_daemon)?;
                let head_digest =
                    seaglass_runtime::process_ports::process_port_blake3_hex(&decoded);
                state.heads_hex.insert(head_digest);
                state.deltas.push(decoded);
            }
        }
        let mut combined = Vec::new();
        for chunk in &state.deltas {
            combined.extend_from_slice(chunk);
        }
        Ok(super::hubdto::PeerSyncResponse {
            schema_version: super::hubdto::CRDT_SYNC_SCHEMA_VERSION.to_string(),
            doc_id: doc_id.to_string(),
            converged_heads_hex: state.heads_hex.iter().cloned().collect(),
            delta_base64: crate::workbench::b64::encode_base64(&combined),
            change_count: state.deltas.len(),
        })
    }

    pub(crate) fn authorize_sync_ticket(
        &self,
        request: &super::hubdto::PeerSyncRequest,
        default_now_epoch_secs: u64,
    ) -> Result<(), crate::errors::DaemonError> {
        let Some(ticket) = request.ticket.as_deref() else {
            return Ok(());
        };
        let has_delta = request
            .delta_base64
            .as_deref()
            .is_some_and(|raw| !raw.trim().is_empty());
        let required_action = if has_delta {
            super::ticketdto::ShareTicketAction::Edit
        } else {
            super::ticketdto::ShareTicketAction::Read
        };
        let decision = super::tickets::verify_share_ticket(
            &self.signing_key,
            &self.revoked_tickets,
            &super::ticketdto::VerifyTicketRequest {
                ticket: ticket.to_string(),
                action: required_action,
                now_epoch_secs: request.now_epoch_secs.unwrap_or(default_now_epoch_secs),
            },
        );
        if !decision.allowed {
            return Err(crate::errors::DaemonError::Forbidden(
                decision
                    .reason
                    .unwrap_or_else(|| "share ticket denied sync action".to_string()),
            ));
        }
        if decision
            .claims
            .as_ref()
            .is_some_and(|claims| claims.doc_id != request.doc_id)
        {
            return Err(crate::errors::DaemonError::Forbidden(
                "share ticket doc_id does not match target document".to_string(),
            ));
        }
        Ok(())
    }

    /// Upsert an ephemeral presence cursor without touching `sync_docs`.
    pub fn upsert_presence(
        &mut self,
        request: super::hubdto::PresenceUpsertRequest,
        now_epoch_ms: u64,
    ) -> Result<super::hubdto::PresenceListResponse, String> {
        let doc_id = request.doc_id.trim();
        let peer_id = request.peer_id.trim();
        let display_label = request.display_label.trim();
        if doc_id.is_empty() || peer_id.is_empty() || display_label.is_empty() {
            return Err("doc_id, peer_id, and display_label must not be empty".to_string());
        }
        let updated_epoch_ms = request.updated_epoch_ms.unwrap_or(now_epoch_ms);
        let doc_map = self.presence_by_doc.entry(doc_id.to_string()).or_default();
        if !doc_map.contains_key(peer_id) && doc_map.len() >= MAX_PRESENCE_PEERS_PER_DOC {
            if let Some(oldest) = doc_map
                .iter()
                .min_by_key(|(k, v)| (v.updated_epoch_ms, k.as_str()))
                .map(|(k, _)| k.clone())
            {
                doc_map.remove(&oldest);
            }
        }
        doc_map.insert(
            peer_id.to_string(),
            super::hubdto::PresenceCursorDto {
                peer_id: peer_id.to_string(),
                display_label: display_label.to_string(),
                node_id: request.node_id,
                column: request.column,
                is_agent: request.is_agent,
                updated_epoch_ms,
            },
        );
        Ok(self.list_presence(doc_id, updated_epoch_ms))
    }

    /// List active non-stale ephemeral cursors for `doc_id`.
    pub fn list_presence(
        &self,
        doc_id: &str,
        now_epoch_ms: u64,
    ) -> super::hubdto::PresenceListResponse {
        let active_peers = self
            .presence_by_doc
            .get(doc_id)
            .map(|peers| {
                peers
                    .values()
                    .filter(|cursor| {
                        now_epoch_ms.saturating_sub(cursor.updated_epoch_ms)
                            <= super::hubdto::DEFAULT_PRESENCE_TTL_MS
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        super::hubdto::PresenceListResponse {
            doc_id: doc_id.to_string(),
            active_peers,
        }
    }
}
