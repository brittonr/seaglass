//! Canonical sorted-key JSON encoding and BLAKE3 receipt sealing for Datalog contract checks.

const CONTRACT_DOMAIN_PREFIX: &str = "seaglass.datalog-contracts.v1\n";
const ESTIMATED_CONTRACT_JSON_BYTES: usize = 512;

/// Compute the deterministic BLAKE3 hex receipt digest for a contract check result.
pub(crate) fn compute_contract_receipt_digest(
    result: &super::rules::DatalogContractCheckResult,
) -> String {
    debug_assert_eq!(
        result.schema_version,
        super::rules::CONTRACT_REPORT_SCHEMA_VERSION
    );
    debug_assert_ne!(CONTRACT_DOMAIN_PREFIX, "");
    let payload = encode_contract_result_json(result, false);
    let mut preimage =
        String::with_capacity(CONTRACT_DOMAIN_PREFIX.len().saturating_add(payload.len()));
    preimage.push_str(CONTRACT_DOMAIN_PREFIX);
    preimage.push_str(&payload);
    seaglass_registry_model::process_port_blake3_hex(preimage.as_bytes())
}

/// Encode `result` as canonical sorted-key JSON (`seaglass.datalog-contracts.v1`).
pub(crate) fn encode_contract_result_json(
    result: &super::rules::DatalogContractCheckResult,
    include_digest: bool,
) -> String {
    debug_assert_ne!(result.schema_version, "");
    debug_assert_ne!(ESTIMATED_CONTRACT_JSON_BYTES, 0);
    let mut writer =
        crate::tabcompare::receipt::JsonWriter::with_capacity(ESTIMATED_CONTRACT_JSON_BYTES);
    writer.push_char('{');
    writer.push_key("evaluated_rule_count", true);
    writer.push_u64(u64::from(result.evaluated_rule_count));
    writer.push_key("passed", false);
    writer.push_bool(result.passed);
    if include_digest {
        writer.push_key("receipt_digest_b3", false);
        writer.push_string(&result.receipt_digest_b3);
    }
    writer.push_key("schema_version", false);
    writer.push_string(&result.schema_version);
    writer.push_key("violation_count", false);
    writer.push_u64(result.violation_count);
    writer.push_key("violations", false);
    write_violations(&mut writer, &result.violations);
    writer.push_char('}');
    writer.into_string()
}

fn write_violations(
    writer: &mut crate::tabcompare::receipt::JsonWriter,
    items: &[super::rules::ContractViolation],
) {
    debug_assert!(items.len() <= super::evalbase::MAX_VIOLATIONS_PER_CHECK);
    debug_assert_ne!(super::evalbase::MAX_VIOLATIONS_PER_CHECK, 0);
    writer.push_char('[');
    for (idx, item) in items.iter().enumerate() {
        if idx > 0 {
            writer.push_char(',');
        }
        writer.push_char('{');
        writer.push_key("column", true);
        writer.push_optional_string(item.column.as_deref());
        writer.push_key("contract_id", false);
        writer.push_string(&item.contract_id);
        writer.push_key("message", false);
        writer.push_string(&item.message);
        writer.push_key("row_index", false);
        match item.row_index {
            Some(row) => writer.push_u64(row),
            None => writer.push_raw("null"),
        }
        writer.push_key("rule_kind", false);
        writer.push_string(&item.rule_kind);
        writer.push_key("table", false);
        writer.push_string(&item.table);
        writer.push_key("witness_digest_b3", false);
        writer.push_string(&item.witness_digest_b3);
        writer.push_char('}');
    }
    writer.push_char(']');
}
