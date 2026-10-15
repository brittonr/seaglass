#[test]
fn strict_pipeline_mode_rejects_successful_node_with_failed_dependency() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [
                { id = "node-a", name = "A" },
                { id = "node-b", name = "B", input_source = "node-a" },
              ],
              state_machine = {
                node_traces = [
                  {
                    node_id = "node-a",
                    initial = "idle",
                    "final" = "error",
                    transitions = [
                      { from = "idle", to = "error", event = "reject", message = "missing input" },
                    ],
                  },
                  {
                    node_id = "node-b",
                    initial = "idle",
                    "final" = "completed",
                    transitions = [
                      { from = "idle", to = "running", event = "start" },
                      { from = "running", to = "completed", event = "complete", dirty = false },
                    ],
                  },
                ],
              },
            }"#,
            "successful dependent with failed upstream trace should fail",
        ),
        "cannot finish successfully",
    );
}

#[test]
fn strict_pipeline_mode_rejects_successful_node_without_dependency_trace() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [
                { id = "node-a", name = "A" },
                { id = "node-b", name = "B", input_source = "node-a" },
              ],
              state_machine = {
                node_traces = [{
                  node_id = "node-b",
                  initial = "idle",
                  "final" = "completed",
                  transitions = [
                    { from = "idle", to = "running", event = "start" },
                    { from = "running", to = "completed", event = "complete", dirty = false },
                  ],
                }],
              },
            }"#,
            "successful dependent without upstream trace should fail",
        ),
        "without a trace",
    );
}

#[test]
fn strict_pipeline_mode_rejects_dirty_fact_mismatch() {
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
                    { from = "idle", to = "idle", event = "mark_dirty", dirty = false },
                  ],
                }],
              },
            }"#,
            "dirty transition must record dirty=true",
        ),
        "dirty=true",
    );
}

#[test]
fn strict_pipeline_mode_rejects_error_state_without_message() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [{ id = "node-a", name = "A" }],
              state_machine = {
                node_traces = [{
                  node_id = "node-a",
                  initial = "idle",
                  "final" = "error",
                  transitions = [
                    { from = "idle", to = "running", event = "start" },
                    { from = "running", to = "error", event = "fail" },
                  ],
                }],
              },
            }"#,
            "error state transition without message should fail",
        ),
        "requires a non-empty message",
    );
}

#[test]
fn strict_pipeline_mode_rejects_reserved_or_ambiguous_node_ids() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [
                { id = "original", name = "A" },
                { id = "node-a:unmatched", name = "B" },
              ],
            }"#,
            "reserved and unmatched-suffix node ids should fail",
        ),
        "reserved for a built-in input source",
    );
}

#[test]
fn strict_pipeline_mode_rejects_unmatched_reference_without_split_source() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [
                { id = "node-a", name = "A" },
                { id = "node-b", name = "B", input_source = "node-a:unmatched" },
              ],
            }"#,
            "unmatched source requires ConditionalSplit",
        ),
        "ConditionalSplit",
    );
}

#[test]
fn strict_pipeline_mode_rejects_unmatched_reference_from_disabled_split_source() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [
                {
                  id = "node-a",
                  name = "A",
                  transformations = [{ "type" = "ConditionalSplit", enabled = false, index = 0 }],
                },
                { id = "node-b", name = "B", input_source = "node-a:unmatched" },
              ],
            }"#,
            "unmatched source requires enabled ConditionalSplit",
        ),
        "enabled ConditionalSplit",
    );
}

#[test]
fn strict_pipeline_mode_rejects_conditional_split_without_condition() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [{
                id = "node-a",
                name = "A",
                transformations = [{ "type" = "ConditionalSplit", index = 0 }],
              }],
            }"#,
            "ConditionalSplit without condition should fail",
        ),
        "params.where_clause or params.condition",
    );
}

#[test]
fn strict_pipeline_mode_rejects_ambiguous_conditional_split_condition_sources() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [{
                id = "node-a",
                name = "A",
                transformations = [{
                  "type" = "ConditionalSplit",
                  params = { where_clause = "age >= 18", condition = "status = 'active'" },
                  index = 0,
                }],
              }],
            }"#,
            "ConditionalSplit with both predicate aliases should fail",
        ),
        "only one of params.where_clause or params.condition",
    );
}
