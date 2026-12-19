#[test]
fn strict_pipeline_rejects_unmodeled_state_machine() {
    let error = strict_pipeline_error(
        r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A" }],
            state_machine = { node_traces = [] } }"#,
        "typed pipeline cannot represent state_machine",
    );
    assert_contract_error_mentions(error, "state_machine: not supported");
}

