#[test]
fn compatibility_pipeline_mode_preserves_legacy_sink_encodings() {
    let value: serde_json::Value = seaglass_config_nickel::evaluator::evaluate_pipeline_with_mode_str(seaglass_config_nickel::evaluator::PipelineContractSource {
        source: r#"{
          version = "legacy",
          io = { output_file = "legacy.csv", output_format = "csv" },
          pipeline = [{
            id = "legacy-output",
            name = "Legacy output",
            transformations = [{ "type" = "Export", params = { path = "legacy.csv", format = "csv" } }],
          }],
        }"#,
        mode: seaglass_config_nickel::evaluator::PipelineContractMode::CompatibilityImport,
    })
    .must("compatibility mode should preserve legacy sink encodings");

    assert_eq!(value["io"]["output_file"], "legacy.csv");
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"))]
fn strict_pipeline_mode_accepts_valid_state_machine_trace() {
    let value: serde_json::Value = seaglass_config_nickel::evaluator::evaluate_pipeline_strict_str(
        r#"let cache_input_hash = 11 in
        let cache_output_hash = 19 in
        {
          version = "0.1.0",
          pipeline = [
            { id = "node-a", name = "A" },
            { id = "node-b", name = "B" },
            { id = "node-c", name = "C" },
          ],
          state_machine = {
            node_traces = [
              {
                node_id = "node-a",
                initial = "idle",
                "final" = "completed",
                transitions = [
                  { from = "idle", to = "idle", event = "mark_dirty", dirty = true },
                  { from = "idle", to = "running", event = "start" },
                  { from = "running", to = "completed", event = "complete", dirty = false },
                ],
              },
              {
                node_id = "node-b",
                initial = "idle",
                "final" = "error",
                transitions = [
                  { from = "idle", to = "error", event = "reject", message = "dependency failed" },
                ],
              },
              {
                node_id = "node-c",
                initial = "idle",
                "final" = "cached",
                transitions = [
                  { from = "idle", to = "cached", event = "cache_hit", input_hash = cache_input_hash, output_hash = cache_output_hash, dirty = false },
                ],
              },
            ],
          },
        }"#,
    )
    .must("strict authored pipeline should accept a valid state-machine trace");

    assert_eq!(
        value["state_machine"]["node_traces"][0]["final"],
        "completed"
    );
}

#[test]
fn strict_pipeline_mode_rejects_illegal_state_machine_transition() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [{ id = "node-a", name = "A" }],
              state_machine = {
                node_traces = [{
                  node_id = "node-a",
                  transitions = [
                    { from = "idle", to = "completed", event = "complete" },
                  ],
                }],
              },
            }"#,
            "illegal state machine transition should fail",
        ),
        "unsupported pipeline state transition",
    );
}

#[test]
fn strict_pipeline_mode_rejects_state_machine_sequence_mismatches() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [{ id = "node-a", name = "A" }],
              state_machine = {
                node_traces = [{
                  node_id = "node-a",
                  initial = "idle",
                  "final" = "completed",
                  transitions = [
                    { from = "idle", to = "running", event = "start" },
                    { from = "idle", to = "running", event = "start" },
                  ],
                }],
              },
            }"#,
            "state machine sequence mismatch should fail",
        ),
        "must equal current state",
    );
}

#[test]
fn strict_pipeline_mode_rejects_start_from_error_without_retry() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [{ id = "node-a", name = "A" }],
              state_machine = {
                node_traces = [{
                  node_id = "node-a",
                  initial = "error",
                  transitions = [
                    { from = "error", to = "running", event = "start" },
                  ],
                }],
              },
            }"#,
            "error state must use retry rather than start",
        ),
        "unsupported pipeline state transition",
    );
}

#[test]
fn strict_pipeline_mode_rejects_message_on_non_error_transition() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [{ id = "node-a", name = "A" }],
              state_machine = {
                node_traces = [{
                  node_id = "node-a",
                  initial = "idle",
                  transitions = [
                    { from = "idle", to = "running", event = "start", message = "not an error" },
                  ],
                }],
              },
            }"#,
            "non-error state transition with message should fail",
        ),
        "message is only allowed",
    );
}

#[test]
fn strict_pipeline_mode_rejects_cache_hit_without_hashes() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [{ id = "node-a", name = "A" }],
              state_machine = {
                node_traces = [{
                  node_id = "node-a",
                  initial = "idle",
                  transitions = [
                    { from = "idle", to = "cached", event = "cache_hit", dirty = false },
                  ],
                }],
              },
            }"#,
            "cache hit without replay hashes should fail",
        ),
        "cache_hit requires input_hash and output_hash",
    );
}

#[test]
fn strict_pipeline_mode_rejects_partial_cache_hash_facts() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [{ id = "node-a", name = "A" }],
              state_machine = {
                node_traces = [{
                  node_id = "node-a",
                  initial = "idle",
                  transitions = [
                    { from = "idle", to = "running", event = "start" },
                    { from = "running", to = "completed", event = "complete", input_hash = 11, dirty = false },
                  ],
                }],
              },
            }"#,
            "cache hashes should be recorded as a pair",
        ),
        "input_hash and output_hash together",
    );
}
