use super::*;

pub(super) fn validate(readiness: &serde_json::Value) -> Result<()> {
    debug_assert!(readiness.is_object());
    debug_assert!(!REQUIRED_TOPOLOGY_FIELDS.is_empty());

    let schema = readiness
        .get("topology_schema")
        .unwrap_or(&serde_json::Value::Null);
    let actual_fields: std::collections::BTreeSet<&str> = schema
        .get("required_fields")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .collect();
    let expected_fields: std::collections::BTreeSet<&str> =
        REQUIRED_TOPOLOGY_FIELDS.iter().copied().collect();
    if actual_fields != expected_fields {
        return Err(Error::TopologyFieldsDrift);
    }

    let excluded_topology_names: std::collections::BTreeSet<&str> = schema
        .get("unsupported_topologies")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .collect();
    for topology in UNSUPPORTED_TOPOLOGIES {
        if !excluded_topology_names.contains(topology) {
            return Err(Error::UnsupportedTopologyMissing { topology });
        }
    }
    Ok(())
}
