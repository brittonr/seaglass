#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_order_is_stable() {
        let ids: Vec<&str> = CONTRACT_FAMILIES.iter().map(|family| family.id).collect();
        assert_eq!(ids, vec!["agent-session", "mcp", "receipt"]);
        assert_eq!(CONTRACT_FAMILIES[0].source_truth, "rust-derived");
        assert!(non_candidate_surface("secrets-and-crypto").is_some());
    }

    #[test]
    fn generated_artifact_paths_are_lexical() {
        let paths: Vec<String> = generated_contract_artifacts()
            .into_iter()
            .map(|(path, _)| path)
            .collect();
        assert_eq!(
            paths,
            vec![
                "seaglass-config-nickel/src/contracts/generated/agent-session.ncl",
                "seaglass-config-nickel/src/contracts/generated/mcp.ncl",
                "seaglass-config-nickel/src/contracts/generated/receipt.ncl",
                "seaglass-config-nickel/src/contracts/generated/registry.ncl",
            ]
        );
    }

    #[test]
    fn generated_contracts_emit_domain_specific_field_contracts() {
        let agent_session = generate_contract_family(&CONTRACT_FAMILIES[0]);
        let mcp = generate_contract_family(&CONTRACT_FAMILIES[1]);
        let receipt = generate_contract_family(&CONTRACT_FAMILIES[2]);

        assert!(agent_session.contains("expected a non-negative integer"));
        assert!(agent_session.contains("expected a non-empty string"));
        assert!(mcp.contains("expected URI-like string"));
        assert!(mcp.contains("expected MIME-like string"));
        assert!(receipt.contains("expected BLAKE3 hex digest"));
        assert!(receipt.contains("expected RFC3339-like timestamp"));
        assert!(receipt.contains("unexpected schema version"));
    }
}
