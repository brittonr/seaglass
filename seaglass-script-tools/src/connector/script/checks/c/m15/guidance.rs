pub fn operator_guidance_json(id: &str) -> serde_json::Value {
    serde_json::json!({
        "status_next_actions": status_next_actions_json(id),
        "schema_discovery": schema_discovery_guidance_json(id),
        "denial_boundary": denial_boundary_guidance_json(id),
        "redacted_receipt_fields": redacted_receipt_fields(id),
        "forbidden_raw_material": forbidden_raw_material_labels(id)
    })
}

pub fn status_next_actions_json(id: &str) -> serde_json::Value {
    serde_json::json!({
        "accepted": accepted_next_action(id),
        "denied": denied_next_action(id),
        "missing_capability": missing_capability_next_action(id),
        "unsupported": unsupported_next_action(id),
        "default_off_live_smoke": default_off_live_smoke_next_action(id)
    })
}

pub fn schema_discovery_guidance_json(id: &str) -> serde_json::Value {
    serde_json::json!({
        "accepted_shape": schema_accepted_shape(id),
        "unsupported_boundary": schema_unsupported_boundary(id),
        "drift_denial": schema_drift_denial(id),
        "pre_external_state": true
    })
}

pub fn denial_boundary_guidance_json(id: &str) -> serde_json::Value {
    serde_json::json!({
        "policy_denied": policy_denied_action(id),
        "missing_authority": missing_authority_action(id),
        "payload_bounds": payload_bounds_action(id),
        "fail_before_external_state": true
    })
}

pub fn redacted_receipt_fields(id: &str) -> &'static [&'static str] {
    match id {
        S3_CONNECTOR_ID => S3_REDACTED_RECEIPT_FIELDS,
        HTTP_WEBHOOK_CONNECTOR_ID => HTTP_WEBHOOK_REDACTED_RECEIPT_FIELDS,
        POSTGRES_CONNECTOR_ID => POSTGRES_REDACTED_RECEIPT_FIELDS,
        _ => LOCAL_DUCKDB_REDACTED_RECEIPT_FIELDS,
    }
}

pub fn forbidden_raw_material_labels(id: &str) -> &'static [&'static str] {
    match id {
        S3_CONNECTOR_ID | HTTP_WEBHOOK_CONNECTOR_ID | POSTGRES_CONNECTOR_ID => {
            NETWORK_FORBIDDEN_MATERIAL_LABELS
        }
        _ => LOCAL_FORBIDDEN_MATERIAL_LABELS,
    }
}

pub fn accepted_next_action(id: &str) -> &'static str {
    match id {
        S3_CONNECTOR_ID => {
            "run only host-approved endpoint/bucket/prefix reads or writes and keep hash-only receipts"
        }
        HTTP_WEBHOOK_CONNECTOR_ID => {
            "run only host-approved request-template source/sink operations and keep hash-only receipts"
        }
        POSTGRES_CONNECTOR_ID => {
            "run only host-approved table/query-hash source/sink operations inside the accepted transaction envelope"
        }
        _ => "keep local-only fixture execution inside the repo-owned metadata boundary",
    }
}

pub fn denied_next_action(id: &str) -> &'static str {
    match id {
        S3_CONNECTOR_ID => {
            "inspect denied capability, endpoint/bucket/prefix hash, policy-version hash, and credential-ref hash before retrying"
        }
        HTTP_WEBHOOK_CONNECTOR_ID => {
            "inspect denied template, endpoint, method, response-contract, pagination, and credential-ref hashes before retrying"
        }
        POSTGRES_CONNECTOR_ID => {
            "inspect denied endpoint/database/schema/table/query, cursor/bookmark, transaction, and credential-ref hashes before retrying"
        }
        _ => {
            "treat credential, network, or external catalog requests as unsupported for the local fixture"
        }
    }
}

pub fn missing_capability_next_action(id: &str) -> &'static str {
    match id {
        S3_CONNECTOR_ID => {
            "add explicit SourceRead or SinkWrite plus Network and CredentialRef authority through host policy, not request parameters"
        }
        HTTP_WEBHOOK_CONNECTOR_ID => {
            "add explicit SourceRead or SinkWrite plus Network and CredentialRef authority through host policy, not headers or URL parameters"
        }
        POSTGRES_CONNECTOR_ID => {
            "add explicit SourceRead or SinkWrite plus Network, CredentialRef, and TransactionalWrite when a sink needs it"
        }
        SQLITE_CONNECTOR_ID => {
            "do not add Network or CredentialRef authority to the local-only SQLite provider"
        }
        _ => "do not add Network or CredentialRef authority to the local-only DuckDB fixture",
    }
}

pub fn unsupported_next_action(id: &str) -> &'static str {
    match id {
        S3_CONNECTOR_ID => {
            "open a separate connector promotion change for broader bucket, arbitrary key, data-lake, admin, or eventing support"
        }
        HTTP_WEBHOOK_CONNECTOR_ID => {
            "open a separate connector promotion change for arbitrary URLs, streaming, crawling, SaaS adapters, or public inbound webhooks"
        }
        POSTGRES_CONNECTOR_ID => {
            "open a separate connector promotion change for arbitrary SQL, broad catalog scans, CDC, admin commands, or broad writes"
        }
        SQLITE_CONNECTOR_ID => {
            "open a separate change for libSQL/Turso, rqlite, ATTACH, extensions, upsert, or browser SQLite support"
        }
        _ => {
            "open a separate runtime profile change for browser DuckDB-Wasm, MotherDuck, remote DuckDB, or HTTPFS/S3 support"
        }
    }
}

pub fn default_off_live_smoke_next_action(id: &str) -> &'static str {
    match id {
        S3_CONNECTOR_ID => {
            "leave live smoke off unless SEAGLASS_S3_LIVE_SMOKE=1 is set with host-owned policy and redacted receipt output"
        }
        HTTP_WEBHOOK_CONNECTOR_ID => {
            "leave live smoke off unless SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE=1 is set with host-owned policy and redacted receipt output"
        }
        POSTGRES_CONNECTOR_ID => {
            "leave live smoke off unless a Postgres live-smoke opt-in env is set with host-owned policy and redacted receipt output"
        }
        _ => "no live smoke exists for the local-only fixture",
    }
}

pub fn schema_accepted_shape(id: &str) -> &'static str {
    match id {
        S3_CONNECTOR_ID => {
            "bounded Parquet/Arrow object payload shape and host-approved prefix inventory/listing metadata"
        }
        HTTP_WEBHOOK_CONNECTOR_ID => {
            "bounded JSON/NDJSON/CSV response contract with template, endpoint, envelope, schema, row, byte, and pagination hashes"
        }
        POSTGRES_CONNECTOR_ID => {
            "bounded table schema discovery with endpoint, database, schema, table, query, cursor, and schema hashes"
        }
        SQLITE_CONNECTOR_ID => {
            "declared-affinity table, projection, or single read-only SELECT with an output schema hash"
        }
        _ => "local fixture table schema metadata only",
    }
}

pub fn schema_unsupported_boundary(id: &str) -> &'static str {
    match id {
        S3_CONNECTOR_ID => "no broad data-lake schema catalog or unrestricted bucket scan",
        HTTP_WEBHOOK_CONNECTOR_ID => {
            "no arbitrary SaaS schema API, crawling, polling, or streaming discovery"
        }
        POSTGRES_CONNECTOR_ID => {
            "no broad catalog scan, arbitrary SQL, CDC, or logical replication discovery"
        }
        SQLITE_CONNECTOR_ID => {
            "no catalog, credential, network, ATTACH, extension, or virtual-table discovery"
        }
        _ => "no connector catalog, credential, network, browser-WASM, or remote DuckDB discovery",
    }
}

pub fn schema_drift_denial(id: &str) -> &'static str {
    match id {
        S3_CONNECTOR_ID => {
            "fail closed on object format, payload, prefix, bookmark, or schema-hash drift"
        }
        HTTP_WEBHOOK_CONNECTOR_ID => {
            "fail closed on response-contract, envelope, pagination, row, byte, or schema drift"
        }
        POSTGRES_CONNECTOR_ID => {
            "fail closed on schema hash, nullability, row-codec, cursor, bookmark, or transaction drift"
        }
        SQLITE_CONNECTOR_ID => {
            "fail closed on mixed storage classes, unknown tables or columns, and incompatible append schemas"
        }
        _ => "fail closed on malformed or duplicate local fixture schema metadata",
    }
}

pub fn policy_denied_action(id: &str) -> &'static str {
    match id {
        S3_CONNECTOR_ID => {
            "deny before client calls when endpoint, bucket, prefix, key, mode, or format is outside policy"
        }
        HTTP_WEBHOOK_CONNECTOR_ID => {
            "deny before client calls when template, endpoint, method, content type, response contract, or pagination is outside policy"
        }
        POSTGRES_CONNECTOR_ID => {
            "deny before client calls when endpoint, database, schema, table, query hash, cursor policy, or transaction policy is outside policy"
        }
        _ => {
            "deny before external state when the request asks for network, credentials, or unsupported SQL"
        }
    }
}

pub fn missing_authority_action(id: &str) -> &'static str {
    match id {
        S3_CONNECTOR_ID => {
            "report missing SourceRead/SinkWrite, Network, or CredentialRef authority by capability name"
        }
        HTTP_WEBHOOK_CONNECTOR_ID => {
            "report missing SourceRead/SinkWrite, Network, or CredentialRef authority by capability name"
        }
        POSTGRES_CONNECTOR_ID => {
            "report missing SourceRead/SinkWrite, Network, CredentialRef, or TransactionalWrite authority by capability name"
        }
        _ => "report unsupported authority without attempting credential or network access",
    }
}

pub fn payload_bounds_action(id: &str) -> &'static str {
    match id {
        S3_CONNECTOR_ID => {
            "report object, inventory, row, or byte limit class without exposing object keys"
        }
        HTTP_WEBHOOK_CONNECTOR_ID => {
            "report status, row, shaped-byte, response-byte, or payload limit class without exposing bodies"
        }
        POSTGRES_CONNECTOR_ID => {
            "report row-codec, discovery, transaction, page, or payload limit class without exposing SQL or row data"
        }
        _ => "report local fixture row or schema bound failures without exposing table data",
    }
}
