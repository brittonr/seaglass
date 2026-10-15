#[cfg(test)]
mod tests {
    use super::*;

    const EXPECTED_GENERATED_CATALOG: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/contracts/generated/schema-catalog.ncl"
    ));
    const MINIMUM_SELECTED_SCHEMA_FAMILIES: usize = 3;

    #[test]
    fn selected_schema_catalog_families_are_valid_and_sorted() {
        let families = selected_schema_catalog_families();

        assert!(families.len() >= MINIMUM_SELECTED_SCHEMA_FAMILIES);
        assert_eq!(Ok(()), validate_schema_catalog(&families));
        assert_eq!("agent-session", families[0].key);
    }

    #[test]
    fn generated_schema_catalog_index_is_fresh() {
        assert_eq!(EXPECTED_GENERATED_CATALOG, render_schema_contract_catalog());
    }

    #[test]
    fn invalid_schema_catalog_family_is_rejected() {
        let invalid = SchemaCatalogFamily {
            key: "invalid",
            source_schema_owner: "owner",
            source_schema_path: "src/example.rs",
            source_schema_dialect: "json-schema-draft-07",
            generated_contract_path: "src/contracts/generated/example.ncl",
            import_path: "example.ncl",
            root_type: "Example",
            generation_strategy: STRATEGY_INSPECTABLE_RECORD,
            positive_fixture_paths: &["tests/fixtures/example.ncl"],
            negative_fixture_owner: "negative owner",
        };

        let err = validate_schema_catalog_family(&invalid).unwrap_err();

        assert_eq!("invalid", err.key);
        assert!(err.message.contains("source_schema_dialect"));
    }

    #[test]
    fn empty_positive_fixture_paths_are_rejected() {
        let invalid = SchemaCatalogFamily {
            key: "invalid-fixtures",
            source_schema_owner: "owner",
            source_schema_path: "src/example.rs",
            source_schema_dialect: SOURCE_DIALECT_RUST_SERDE,
            generated_contract_path: "src/contracts/generated/example.ncl",
            import_path: "example.ncl",
            root_type: "Example",
            generation_strategy: STRATEGY_INSPECTABLE_RECORD,
            positive_fixture_paths: &[],
            negative_fixture_owner: "negative owner",
        };

        let err = validate_schema_catalog_family(&invalid).unwrap_err();

        assert_eq!("invalid-fixtures", err.key);
        assert!(err.message.contains("positive_fixture_paths"));
    }

    #[test]
    fn duplicate_or_unsorted_schema_family_keys_are_rejected() {
        let first = SchemaCatalogFamily {
            key: "z-last",
            source_schema_owner: "owner",
            source_schema_path: "src/last.rs",
            source_schema_dialect: SOURCE_DIALECT_RUST_SERDE,
            generated_contract_path: "src/contracts/generated/last.ncl",
            import_path: "last.ncl",
            root_type: "Last",
            generation_strategy: STRATEGY_INSPECTABLE_RECORD,
            positive_fixture_paths: &["tests/fixtures/last.ncl"],
            negative_fixture_owner: "negative owner",
        };
        let second = SchemaCatalogFamily {
            key: "a-first",
            source_schema_owner: "owner",
            source_schema_path: "src/first.rs",
            source_schema_dialect: SOURCE_DIALECT_RUST_SERDE,
            generated_contract_path: "src/contracts/generated/first.ncl",
            import_path: "first.ncl",
            root_type: "First",
            generation_strategy: STRATEGY_INSPECTABLE_RECORD,
            positive_fixture_paths: &["tests/fixtures/first.ncl"],
            negative_fixture_owner: "negative owner",
        };

        let err = validate_schema_catalog(&[first, second]).unwrap_err();

        assert_eq!("a-first", err.key);
        assert!(err.message.contains("sorted"));
    }
}
