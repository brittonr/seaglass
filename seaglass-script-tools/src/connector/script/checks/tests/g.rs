fn assembler_fixture(name: &str) -> serde_json::Value {
    let path = repo_root()
        .join("docs/fixtures/connector-production-evidence-assembler")
        .join(name);
    serde_json::from_str(&read(path).expect("assembler fixture should be readable"))
        .expect("assembler fixture should parse")
}

#[test]

fn production_evidence_assembler_accepts_adapters() {
    for (name, connector_id) in [
        ("s3-input.synthetic-redacted.json", "s3-object-store"),
        ("http-webhook-input.synthetic-redacted.json", "http-webhook"),
        (
            "postgres-input.synthetic-redacted.json",
            "postgres-database",
        ),
    ] {
        let input = assembler_fixture(name);
        let output = assemble_production_evidence(&input)
            .expect("assembler should produce connector-specific evidence");

        assert_eq!(output["connector_id"], connector_id);
        assert_eq!(output["state"]["production_supported"], false);
        assert_eq!(output["state"]["eligible_for_promotion"], true);
        assert_eq!(output["state"]["non_promoting"], false);
        validate_output(connector_id, &output)
            .expect("assembled evidence should pass the connector promotion checker");
    }
}

#[test]


fn production_evidence_assembler_rejects_negative_fixtures() {
    for (name, expected_error) in [
        ("negative-missing-family.json", "missing evidence family"),
        ("negative-stale-target.json", "stale target metadata"),
        (
            "negative-synthetic-as-live.json",
            "synthetic-as-live source",
        ),
        ("negative-raw-authority.json", "raw authority material"),
    ] {
        let input = assembler_fixture(name);
        let error = assemble_production_evidence(&input)
            .expect_err("negative assembler fixture should fail closed");

        assert!(
            error.contains(expected_error),
            "unexpected error for {name}: {error}"
        );
    }
}

