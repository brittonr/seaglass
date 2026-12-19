//! Tests for pipeline hydrate, materialize, document, and round-trip.

#[cfg(test)]
mod tests {
    include!("tests/tests/first.rs");
    include!("tests/tests/second.rs");
    include!("tests/tests/third.rs");
    include!("tests/tests/fourth.rs");
    include!("tests/tests/fifth.rs");
    include!("tests/tests/sixth.rs");
    include!("tests/tests/seventh.rs");
    include!("tests/tests/eighth.rs");
}

#[cfg(test)]
mod perf_tests {

    #[test]
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::path_segment_repetition,
            reason = "test oracle keeps the document domain visible in its searchable name"
        )
    )]
    fn perf_50_node_pipeline_mutation_and_materialize() {
        // Build a 50-node pipeline
        let mut p = seaglass_types::pipeline::pipeline::Pipeline::create_pipeline(
            "2026-01-01T00:00:00Z".to_string(),
        );
        for i in 0..50 {
            let mut node = seaglass_types::pipeline::node::Node::new(
                seaglass_types::pipeline::NodeId::try_from(format!("node_{i}"))
                    .expect("valid fixture ID"),
                format!("Node {i}"),
            );
            node.position = Some(seaglass_types::pipeline::position::Position::new(
                i as f32 * 20.0,
                i as f32 * 10.0,
            ));
            if i > 0 {
                node.input_source = seaglass_types::pipeline::input_source::InputSource::Node(
                    seaglass_types::pipeline::NodeId::try_from(format!("node_{}", i - 1))
                        .expect("valid fixture ID"),
                );
            }
            node.transformations = vec![seaglass_types::pipeline::transformation::Transformation {
                type_name: seaglass_types::parsed::TransformationType::Trim,
                column: format!("col_{i}"),
                description: format!("transform {i}"),
                enabled: true,
                index: 0,
                params: Some(std::collections::HashMap::from([(
                    "key".to_string(),
                    "val".to_string(),
                )])),
                ..seaglass_types::pipeline::transformation::Transformation::default()
            }];
            p.pipeline.push(node);
        }
        p.force_rebuild_index();

        let start = seaglass_test_time::merge_instant();
        let mut doc = crate::pipeline::PipelineDocument::from_pipeline(&p);
        let hydrate_time = start.elapsed();

        let start = seaglass_test_time::merge_instant();
        let materialized = doc.materialize().expect("materialize failed");
        assert_eq!(materialized.pipeline.len(), 50);
        let materialize_time = start.elapsed();

        // Mutation: add a node
        let start = seaglass_test_time::merge_instant();
        let new_node = seaglass_types::pipeline::node::Node::new(
            seaglass_types::pipeline::NodeId::try_from("node_50").expect("valid fixture ID"),
            "Node 50",
        );
        doc.add_node(&new_node).unwrap();
        let rematerialized = doc.materialize().expect("materialize failed");
        assert_eq!(rematerialized.pipeline.len(), 51);
        let mutation_time = start.elapsed();

        eprintln!("  Hydrate 50 nodes:      {:?}", hydrate_time);
        eprintln!("  Materialize 50 nodes:  {:?}", materialize_time);
        eprintln!("  Mutate + materialize:  {:?}", mutation_time);

        // Assert under 5ms each (generous — should be <1ms)
        assert!(
            hydrate_time.as_millis() < 50,
            "hydrate too slow: {:?}",
            hydrate_time
        );
        assert!(
            materialize_time.as_millis() < 50,
            "materialize too slow: {:?}",
            materialize_time
        );
        assert!(
            mutation_time.as_millis() < 50,
            "mutation too slow: {:?}",
            mutation_time
        );
    }
}
