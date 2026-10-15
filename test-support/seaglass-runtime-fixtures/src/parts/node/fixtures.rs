/// Positive transform fixture covering deterministic single-column mutation.
#[must_use]
pub fn uppercase_node_fixture() -> NodeFixture {
    let input = uppercase_fixture_table(["alice", "bob"]);
    NodeFixture {
        id: UPPERCASE_FIXTURE_ID.to_string(),
        version: NODE_FIXTURE_SUPPORTED_VERSION,
        node: uppercase_fixture_node(),
        primary_input: input,
        secondary_input: None,
        options: deterministic_node_fixture_options(),
        expectation: NodeFixtureExpectation::Positive {
            output: uppercase_fixture_table(["ALICE", "BOB"]),
            diagnostics: Vec::new(),
        },
    }
}

fn uppercase_fixture_node() -> NodeFixtureSpec {
    NodeFixtureSpec {
        id: NODE_ID_UPPERCASE.to_string(),
        label: "Uppercase name".to_string(),
        operation: NodeFixtureOperation::UppercaseColumn {
            column: COLUMN_NAME.to_string(),
        },
    }
}

fn uppercase_fixture_table(names: [&str; 2]) -> FixtureTable {
    FixtureTable {
        columns: vec![COLUMN_NAME.to_string(), COLUMN_STATUS.to_string()],
        rows: vec![
            vec![
                FixtureValue::Text(names[0].to_string()),
                FixtureValue::Text("new".to_string()),
            ],
            vec![
                FixtureValue::Text(names[1].to_string()),
                FixtureValue::Text("ready".to_string()),
            ],
        ],
    }
}

/// Positive validation fixture covering diagnostic-free valid rows.
#[must_use]
pub fn validation_node_fixture() -> NodeFixture {
    NodeFixture {
        id: VALIDATION_FIXTURE_ID.to_string(),
        version: NODE_FIXTURE_SUPPORTED_VERSION,
        node: NodeFixtureSpec {
            id: NODE_ID_VALIDATION.to_string(),
            label: "Require status".to_string(),
            operation: NodeFixtureOperation::RequireNonNull {
                column: COLUMN_STATUS.to_string(),
            },
        },
        primary_input: FixtureTable {
            columns: vec![COLUMN_ID.to_string(), COLUMN_STATUS.to_string()],
            rows: vec![
                vec![
                    FixtureValue::Integer(1),
                    FixtureValue::Text("new".to_string()),
                ],
                vec![
                    FixtureValue::Integer(2),
                    FixtureValue::Text("ready".to_string()),
                ],
            ],
        },
        secondary_input: None,
        options: deterministic_node_fixture_options(),
        expectation: NodeFixtureExpectation::Positive {
            output: FixtureTable {
                columns: vec![COLUMN_ID.to_string(), COLUMN_STATUS.to_string()],
                rows: vec![
                    vec![
                        FixtureValue::Integer(1),
                        FixtureValue::Text("new".to_string()),
                    ],
                    vec![
                        FixtureValue::Integer(2),
                        FixtureValue::Text("ready".to_string()),
                    ],
                ],
            },
            diagnostics: Vec::new(),
        },
    }
}

/// Positive join fixture covering a secondary input table.
#[must_use]
pub fn join_node_fixture() -> NodeFixture {
    NodeFixture {
        id: JOIN_FIXTURE_ID.to_string(),
        version: NODE_FIXTURE_SUPPORTED_VERSION,
        node: NodeFixtureSpec {
            id: NODE_ID_JOIN.to_string(),
            label: "Join score".to_string(),
            operation: NodeFixtureOperation::JoinByKey {
                left_key: COLUMN_ID.to_string(),
                right_key: COLUMN_ID.to_string(),
                right_value_column: COLUMN_SCORE.to_string(),
                output_column: COLUMN_JOINED_SCORE.to_string(),
            },
        },
        primary_input: FixtureTable {
            columns: vec![COLUMN_ID.to_string(), COLUMN_NAME.to_string()],
            rows: vec![
                vec![
                    FixtureValue::Integer(1),
                    FixtureValue::Text("alice".to_string()),
                ],
                vec![
                    FixtureValue::Integer(2),
                    FixtureValue::Text("bob".to_string()),
                ],
            ],
        },
        secondary_input: Some(FixtureTable {
            columns: vec![COLUMN_ID.to_string(), COLUMN_SCORE.to_string()],
            rows: vec![
                vec![FixtureValue::Integer(1), FixtureValue::Integer(90)],
                vec![FixtureValue::Integer(2), FixtureValue::Integer(95)],
            ],
        }),
        options: deterministic_node_fixture_options(),
        expectation: NodeFixtureExpectation::Positive {
            output: FixtureTable {
                columns: vec![
                    COLUMN_ID.to_string(),
                    COLUMN_NAME.to_string(),
                    COLUMN_JOINED_SCORE.to_string(),
                ],
                rows: vec![
                    vec![
                        FixtureValue::Integer(1),
                        FixtureValue::Text("alice".to_string()),
                        FixtureValue::Integer(90),
                    ],
                    vec![
                        FixtureValue::Integer(2),
                        FixtureValue::Text("bob".to_string()),
                        FixtureValue::Integer(95),
                    ],
                ],
            },
            diagnostics: Vec::new(),
        },
    }
}

/// Positive export-like fixture that proves no file or browser shell is required.
#[must_use]
pub fn export_preview_node_fixture() -> NodeFixture {
    let input = export_fixture_table();
    NodeFixture {
        id: EXPORT_FIXTURE_ID.to_string(),
        version: NODE_FIXTURE_SUPPORTED_VERSION,
        node: export_fixture_node(),
        primary_input: input.clone(),
        secondary_input: None,
        options: deterministic_node_fixture_options(),
        expectation: NodeFixtureExpectation::Positive {
            output: input,
            diagnostics: vec![export_preview_diagnostic(EXPORT_FORMAT_JSON)],
        },
    }
}

fn export_fixture_node() -> NodeFixtureSpec {
    NodeFixtureSpec {
        id: NODE_ID_EXPORT.to_string(),
        label: "Preview export".to_string(),
        operation: NodeFixtureOperation::ExportPreview {
            format: EXPORT_FORMAT_JSON.to_string(),
        },
    }
}

fn export_fixture_table() -> FixtureTable {
    FixtureTable {
        columns: vec![COLUMN_ID.to_string(), COLUMN_NAME.to_string()],
        rows: vec![vec![
            FixtureValue::Integer(1),
            FixtureValue::Text("alice".to_string()),
        ]],
    }
}

fn deterministic_node_fixture_options() -> NodeFixtureOptions {
    NodeFixtureOptions {
        timestamp: FIXED_NODE_FIXTURE_TIMESTAMP.to_string(),
        forbid_shell_effects: true,
        timeout_millis: Some(NODE_FIXTURE_MIN_TIMEOUT_MILLIS),
    }
}
