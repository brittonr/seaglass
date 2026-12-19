//! Parallel command tests: run identical commands through DirectStateAccess
//! and DocumentStateAccess, verify both produce the same pipeline state.
//!
//! This validates that the Automerge-backed path is a faithful substitute
//! for the direct mutation path.

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use chrono::{DateTime, Utc};
    use seaglass_kernel::editor::Position;
    use seaglass_kernel::pipeline::InputSource;
    use seaglass_types::parsed::TransformationType;
    use seaglass_types::pipeline::node::Node;
    use seaglass_types::pipeline::pipeline::Pipeline;
    use seaglass_types::pipeline::transformation::Transformation;

    use crate::commands::node_commands::{AddNodeCommand, DeleteNodeCommand, MoveNodeCommand};
    use crate::commands::transformation_commands::{
        AddTransformationCommand, DeleteTransformationCommand,
    };
    use crate::commands::Command;
    use crate::document_state_access::DocumentStateAccess;
    use crate::state_access::{DirectStateAccess, StateAccess};

    use seaglass_test_time::merge_instant;

    const SEED_NODE_COUNT: usize = 2;

    // -----------------------------------------------------------------------
    // Helpers
    // -----------------------------------------------------------------------

    fn fixed_timestamp() -> DateTime<Utc> {
        let Ok(timestamp) = chrono::DateTime::parse_from_rfc3339("2026-04-10T00:00:00Z") else {
            panic!("invalid fixed timestamp literal");
        };
        timestamp.with_timezone(&Utc)
    }

    fn expect_ok<T, E: std::fmt::Debug>(result: Result<T, E>, context: &str) -> T {
        match result {
            Ok(value) => value,
            Err(error) => panic!("{context}: {error:?}"),
        }
    }

    fn document_state(pipeline: Pipeline) -> DocumentStateAccess {
        expect_ok(
            DocumentStateAccess::from_pipeline(pipeline),
            "document state should materialize",
        )
    }

    struct NodeFixture<'a> {
        id: &'a str,
        name: &'a str,
    }

    fn make_node(fixture: NodeFixture<'_>) -> Node {
        let mut n = Node::new(
            (fixture.id).try_into().expect("valid fixture ID"),
            fixture.name,
        );
        n.input_source = InputSource::Original;
        n.position = Some(Position::new(100.0, 200.0));
        n
    }

    fn make_transform(col: &str, idx: u32) -> Transformation {
        Transformation {
            type_name: TransformationType::Trim,
            column: col.to_string(),
            description: "test transform".to_string(),
            enabled: true,
            index: idx,
            params: Some(HashMap::from([("key".to_string(), "val".to_string())])),
            ..Transformation::default()
        }
    }

    fn seed_pipeline() -> Pipeline {
        let mut p = Pipeline::create_pipeline("2026-01-01T00:00:00Z".to_string());
        let mut n1 = make_node(NodeFixture {
            id: "node_1",
            name: "First",
        });
        n1.transformations = vec![make_transform("col_a", 0)];
        let n2 = make_node(NodeFixture {
            id: "node_2",
            name: "Second",
        });
        p.pipeline = vec![n1, n2];
        p.force_rebuild_index();
        p
    }

    /// Compare two pipelines on the fields that survive the Automerge round-trip.
    /// Skips #[serde(skip)] fields (runtime state like original_df, dirty, etc.)
    fn assert_same_pipeline(direct: &Pipeline, doc: &Pipeline, context: &str) {
        assert_eq!(
            direct.pipeline.len(),
            doc.pipeline.len(),
            "{context}: node count"
        );
        for (i, (dn, an)) in direct.pipeline.iter().zip(doc.pipeline.iter()).enumerate() {
            assert_eq!(dn.id, an.id, "{context}: node[{i}].id");
            assert_eq!(dn.name, an.name, "{context}: node[{i}].name");
            assert_eq!(
                dn.input_source, an.input_source,
                "{context}: node[{i}].input_source"
            );
            assert_eq!(
                dn.transformations.len(),
                an.transformations.len(),
                "{context}: node[{i}].transformations.len"
            );
            for (j, (dt, at)) in dn
                .transformations
                .iter()
                .zip(an.transformations.iter())
                .enumerate()
            {
                assert_eq!(
                    dt.column, at.column,
                    "{context}: node[{i}].transform[{j}].column"
                );
                assert_eq!(
                    dt.enabled, at.enabled,
                    "{context}: node[{i}].transform[{j}].enabled"
                );
                assert_eq!(
                    dt.params, at.params,
                    "{context}: node[{i}].transform[{j}].params"
                );
            }
        }
    }

    /// Run a command through both state access types and compare results.
    fn run_parallel<F>(label: &str, make_cmd: F)
    where
        F: Fn() -> Box<dyn crate::commands::Command>,
    {
        let seed = seed_pipeline();

        let mut direct = DirectStateAccess::new(seed.clone());
        let mut doc = document_state(seed);

        let mut cmd_direct = make_cmd();
        let mut cmd_doc = make_cmd();

        cmd_direct
            .execute(&mut direct)
            .unwrap_or_else(|e| panic!("{label} direct: {e}"));
        cmd_doc
            .execute(&mut doc)
            .unwrap_or_else(|e| panic!("{label} doc: {e}"));

        // Sync doc state back to Automerge so next read reflects mutations
        doc.sync().expect("document sync should succeed");

        assert_same_pipeline(direct.read(), doc.read(), label);
    }

    // -----------------------------------------------------------------------
    // Individual command parallel tests
    // -----------------------------------------------------------------------

    #[test]
    fn parallel_add_node() {
        run_parallel("AddNode", || {
            Box::new(AddNodeCommand::new_at(
                make_node(NodeFixture {
                    id: "node_3",
                    name: "Third",
                }),
                fixed_timestamp(),
            ))
        });
    }

    #[test]
    fn parallel_delete_node() {
        run_parallel("DeleteNode", || {
            Box::new(DeleteNodeCommand::new_at("node_1", fixed_timestamp()))
        });
    }

    #[test]
    fn delete_node_keeps_direct_lookup_index_coherent() {
        let seed = seed_pipeline();
        let mut direct = DirectStateAccess::new(seed);
        let mut command = DeleteNodeCommand::new_at("node_1", fixed_timestamp());

        expect_ok(command.execute(&mut direct), "delete node_1");

        let state = direct.read();
        assert!(
            state.get_node_by_id("node_1").is_none(),
            "deleted node must be absent from lookup index"
        );
        assert_eq!(
            state
                .get_node_by_id("node_2")
                .map(|node| node.name.as_str()),
            Some("Second"),
            "remaining node must remain reachable by ID after deletion"
        );
    }

    #[test]
    fn delete_missing_node_preserves_direct_lookup_index() {
        let seed = seed_pipeline();
        let mut direct = DirectStateAccess::new(seed);
        let mut command = DeleteNodeCommand::new_at("missing_node", fixed_timestamp());

        let result = command.execute(&mut direct);

        assert!(result.is_err(), "missing node deletion should fail");
        let state = direct.read();
        assert_eq!(
            state.pipeline.len(),
            SEED_NODE_COUNT,
            "failed deletion must preserve node count"
        );
        assert_eq!(
            state
                .get_node_by_id("node_2")
                .map(|node| node.name.as_str()),
            Some("Second"),
            "failed deletion must not corrupt lookup index"
        );
    }

    #[test]
    fn parallel_move_node() {
        run_parallel("MoveNode", || {
            Box::new(MoveNodeCommand::new_at(
                "node_1",
                (500.0, 600.0),
                merge_instant(),
                fixed_timestamp(),
            ))
        });
    }

    #[test]
    fn parallel_add_transformation() {
        run_parallel("AddTransformation", || {
            Box::new(AddTransformationCommand::new_at(
                "node_2".to_string(),
                make_transform("new_col", 0),
                fixed_timestamp(),
            ))
        });
    }

    #[test]
    fn parallel_delete_transformation() {
        run_parallel("DeleteTransformation", || {
            Box::new(DeleteTransformationCommand::new_at(
                "node_1".to_string(),
                0,
                fixed_timestamp(),
            ))
        });
    }

    // -----------------------------------------------------------------------
    // Sequential command tests
    // -----------------------------------------------------------------------

    #[test]
    fn parallel_add_then_delete_node() {
        let seed = seed_pipeline();
        debug_assert!(!seed.pipeline.is_empty(), "seed pipeline must not be empty");
        debug_assert!(
            seed.get_node_by_id("node_1").is_some(),
            "seed must contain node_1"
        );

        let mut direct = DirectStateAccess::new(seed.clone());
        let mut doc = document_state(seed);

        // Add node_3
        let mut cmd1_d = AddNodeCommand::new_at(
            make_node(NodeFixture {
                id: "node_3",
                name: "Third",
            }),
            fixed_timestamp(),
        );
        let mut cmd1_a = AddNodeCommand::new_at(
            make_node(NodeFixture {
                id: "node_3",
                name: "Third",
            }),
            fixed_timestamp(),
        );
        expect_ok(cmd1_d.execute(&mut direct), "execute cmd1_d");
        expect_ok(cmd1_a.execute(&mut doc), "execute cmd1_a");
        doc.sync().expect("document sync should succeed");
        assert_same_pipeline(direct.read(), doc.read(), "after add");

        // Delete node_1
        let mut cmd2_d = DeleteNodeCommand::new_at("node_1", fixed_timestamp());
        let mut cmd2_a = DeleteNodeCommand::new_at("node_1", fixed_timestamp());
        expect_ok(cmd2_d.execute(&mut direct), "execute cmd2_d");
        expect_ok(cmd2_a.execute(&mut doc), "execute cmd2_a");
        doc.sync().expect("document sync should succeed");
        assert_same_pipeline(direct.read(), doc.read(), "after delete");
    }

    #[test]
    fn parallel_add_node_then_add_transform() {
        let seed = seed_pipeline();

        let mut direct = DirectStateAccess::new(seed.clone());
        let mut doc = document_state(seed);

        // Add node_3
        let mut cmd1_d = AddNodeCommand::new_at(
            make_node(NodeFixture {
                id: "node_3",
                name: "Third",
            }),
            fixed_timestamp(),
        );
        let mut cmd1_a = AddNodeCommand::new_at(
            make_node(NodeFixture {
                id: "node_3",
                name: "Third",
            }),
            fixed_timestamp(),
        );
        expect_ok(cmd1_d.execute(&mut direct), "execute cmd1_d");
        expect_ok(cmd1_a.execute(&mut doc), "execute cmd1_a");
        doc.sync().expect("document sync should succeed");
        assert_eq!(direct.read().pipeline.len(), 3);
        assert_eq!(doc.read().pipeline.len(), 3);

        // Add transform to node_3
        let mut cmd2_d = AddTransformationCommand::new_at(
            "node_3".to_string(),
            make_transform("col_x", 0),
            fixed_timestamp(),
        );
        let mut cmd2_a = AddTransformationCommand::new_at(
            "node_3".to_string(),
            make_transform("col_x", 0),
            fixed_timestamp(),
        );
        expect_ok(cmd2_d.execute(&mut direct), "execute cmd2_d");
        expect_ok(cmd2_a.execute(&mut doc), "execute cmd2_a");
        doc.sync().expect("document sync should succeed");

        assert_same_pipeline(direct.read(), doc.read(), "add node + transform");
    }

    // Undo is now handled at the document layer (DocumentUndoSupport).
    // See tests/undo_equivalence.rs for undo coverage.
}
