#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Property comparison against an independent bounded graph reference.
//!
//! Inputs are generated at test time: directed edges over a small node domain
//! (so duplicates and cycles are frequent), nullable endpoints, failure seeds,
//! and a row permutation. The reference uses plain breadth-first traversal.

#[cfg(test)]
mod properties {
    use proptest::prelude::*;
    use seaglass_datalog_analysis as analysis;
    use std::collections::{BTreeMap, BTreeSet, VecDeque};

    const VERSION: u32 = 1;
    const EDGE: &str = "edge";
    const FAILED: &str = "failed";
    const REACH: &str = "reach";
    const CYCLE: &str = "cycle";
    const SHARED: &str = "shared";
    const BLOCKED: &str = "blocked";
    const UNBOUNDED_LISTING: u32 = 1_000_000;
    const UNBOUNDED_STEPS: u32 = 1_000_000;

    type Pair = (Option<i64>, Option<i64>);
    type Tuples = BTreeMap<String, BTreeSet<Vec<i64>>>;

    fn var(name: &str) -> analysis::Term {
        analysis::Term::var(name)
    }

    fn atom(relation: &str, terms: &[&str]) -> analysis::Literal {
        analysis::Literal::Atom(analysis::Atom::new(relation, terms.iter().map(|name| var(name)).collect()))
    }

    fn rule(id: &str, head: (&str, &[&str]), body: Vec<analysis::Literal>) -> analysis::Rule {
        analysis::Rule {
            id: id.to_string(),
            head: analysis::Atom::new(head.0, head.1.iter().map(|name| var(name)).collect()),
            body,
        }
    }

    /// Closure, cycles, shared dependencies and failed-prerequisite propagation.
    fn program() -> analysis::Program {
        let int = analysis::ValueType::Int;
        analysis::Program {
            schema_version: VERSION,
            inputs: vec![
                analysis::RelationDecl::new(EDGE, vec![int, int]),
                analysis::RelationDecl::new(FAILED, vec![int]),
            ],
            derived: vec![
                analysis::RelationDecl::new(REACH, vec![int, int]),
                analysis::RelationDecl::new(CYCLE, vec![int]),
                analysis::RelationDecl::new(SHARED, vec![int, int]),
                analysis::RelationDecl::new(BLOCKED, vec![int]),
            ],
            rules: vec![
                rule("reach-base", (REACH, &["x", "y"]), vec![atom(EDGE, &["x", "y"])]),
                rule("reach-step", (REACH, &["x", "z"]), vec![atom(REACH, &["x", "y"]), atom(EDGE, &["y", "z"])]),
                rule("cycle", (CYCLE, &["x"]), vec![atom(REACH, &["x", "x"])]),
                rule(
                    "shared",
                    (SHARED, &["a", "b"]),
                    vec![
                        atom(REACH, &["a", "c"]),
                        atom(REACH, &["b", "c"]),
                        analysis::Literal::NotEqual(var("a"), var("b")),
                    ],
                ),
                rule("blocked-seed", (BLOCKED, &["x"]), vec![atom(FAILED, &["x"])]),
                rule("blocked-step", (BLOCKED, &["y"]), vec![atom(EDGE, &["y", "x"]), atom(BLOCKED, &["x"])]),
            ],
            violations: [REACH, CYCLE, SHARED, BLOCKED].iter().map(ToString::to_string).collect(),
        }
    }

    fn cell(value: Option<i64>) -> analysis::Value {
        value.map_or(analysis::Value::Null, analysis::Value::Int)
    }

    fn relation(rows: Vec<Vec<analysis::Value>>, columns: usize) -> analysis::Relation {
        let rows = rows
            .into_iter()
            .zip(0_u64..)
            .map(|(values, original_row)| analysis::Row {
                values,
                original_row: Some(original_row),
            })
            .collect();
        analysis::Relation::new(vec![analysis::ValueType::Int; columns], VERSION, rows).expect("generated rows fit")
    }

    fn slots(pairs: &[Pair], failed: &[Option<i64>]) -> Vec<analysis::InputSlot> {
        let edge_rows = pairs.iter().map(|(from, to)| vec![cell(*from), cell(*to)]).collect();
        let failed_rows = failed.iter().map(|node| vec![cell(*node)]).collect();
        vec![
            analysis::InputSlot::complete(analysis::SlotTarget { relation: EDGE, node_id: "edges-node" }, relation(edge_rows, 2)),
            analysis::InputSlot::complete(analysis::SlotTarget { relation: FAILED, node_id: "failures-node" }, relation(failed_rows, 1)),
        ]
    }

    fn limits() -> analysis::Limits {
        let mut limits = analysis::Limits::standard();
        limits.max_listed_violations = UNBOUNDED_LISTING;
        limits.max_explanation_steps = UNBOUNDED_STEPS;
        limits
    }

    fn analyze(pairs: &[Pair], failed: &[Option<i64>], limits: analysis::Limits) -> analysis::AnalysisReport {
        let program = program();
        let slots = slots(pairs, failed);
        let revisions = analysis::Revisions {
            pipeline: "generated".to_string(),
            rules: "generated".to_string(),
        };
        analysis::analyze(analysis::Request {
            program: &program,
            revisions: &revisions,
            inputs: &slots,
            limits,
            disclosure: analysis::Disclosure::Included,
        })
    }

    fn ints(values: &[analysis::Value]) -> Vec<i64> {
        values
            .iter()
            .map(|value| match value {
                analysis::Value::Int(number) => *number,
                other => panic!("unexpected derived value {other:?}"),
            })
            .collect()
    }

    fn derived(report: &analysis::AnalysisReport) -> Tuples {
        let mut tuples = Tuples::new();
        for violation in &report.violations {
            let values = violation.values.as_deref().expect("disclosed values");
            tuples.entry(violation.relation.clone()).or_default().insert(ints(values));
        }
        tuples
    }

    /// Independent reference: adjacency sets and breadth-first traversal.
    fn reference(pairs: &[Pair], failed: &[Option<i64>]) -> Tuples {
        let mut successors: BTreeMap<i64, BTreeSet<i64>> = BTreeMap::new();
        let mut predecessors: BTreeMap<i64, BTreeSet<i64>> = BTreeMap::new();
        for (from, to) in pairs {
            if let (Some(from), Some(to)) = (from, to) {
                successors.entry(*from).or_default().insert(*to);
                predecessors.entry(*to).or_default().insert(*from);
            }
        }
        let reach: BTreeMap<i64, BTreeSet<i64>> = successors
            .keys()
            .map(|source| (*source, traverse(&successors, successors[source].iter().copied())))
            .collect();
        let mut tuples = Tuples::new();
        for (source, targets) in &reach {
            for target in targets {
                tuples.entry(REACH.to_string()).or_default().insert(vec![*source, *target]);
            }
            if targets.contains(source) {
                tuples.entry(CYCLE.to_string()).or_default().insert(vec![*source]);
            }
            for (other, other_targets) in &reach {
                if other != source && !targets.is_disjoint(other_targets) {
                    tuples.entry(SHARED.to_string()).or_default().insert(vec![*source, *other]);
                }
            }
        }
        for node in traverse(&predecessors, failed.iter().flatten().copied()) {
            tuples.entry(BLOCKED.to_string()).or_default().insert(vec![node]);
        }
        tuples
    }

    /// Nodes reached from `start` (inclusive) along `edges`.
    fn traverse(edges: &BTreeMap<i64, BTreeSet<i64>>, start: impl Iterator<Item = i64>) -> BTreeSet<i64> {
        let mut seen: BTreeSet<i64> = BTreeSet::new();
        let mut queue: VecDeque<i64> = VecDeque::new();
        for node in start {
            if seen.insert(node) {
                queue.push_back(node);
            }
        }
        while let Some(node) = queue.pop_front() {
            for next in edges.get(&node).into_iter().flatten() {
                if seen.insert(*next) {
                    queue.push_back(*next);
                }
            }
        }
        seen
    }

    /// Check that an explanation's records alone support its violation.
    fn check_witness(violation: &analysis::Violation, pairs: &[Pair], failed: &[Option<i64>]) {
        let explanation = &violation.explanation;
        assert_eq!(explanation.completeness, analysis::ExplanationCompleteness::Complete);
        let mut used: BTreeMap<i64, BTreeSet<i64>> = BTreeMap::new();
        let mut seeds = BTreeSet::new();
        for record in &explanation.records {
            let row = usize::try_from(record.position).expect("position fits");
            match record.relation.as_str() {
                EDGE => {
                    let (from, to) = pairs[row];
                    used.entry(from.expect("joined edge")).or_default().insert(to.expect("joined edge"));
                }
                FAILED => {
                    seeds.insert(failed[row].expect("joined seed"));
                }
                other => panic!("unexpected record relation {other}"),
            }
            assert_eq!(record.original_row, Some(record.position));
        }
        let values = ints(violation.values.as_deref().expect("disclosed values"));
        let reached = |from: i64| traverse(&used, used.get(&from).into_iter().flatten().copied());
        let is_supported = match violation.relation.as_str() {
            REACH => reached(values[0]).contains(&values[1]),
            CYCLE => reached(values[0]).contains(&values[0]),
            SHARED => !reached(values[0]).is_disjoint(&reached(values[1])),
            BLOCKED => seeds.contains(&values[0]) || !reached(values[0]).is_disjoint(&seeds),
            other => panic!("unexpected violation relation {other}"),
        };
        assert!(is_supported, "witness records must support {}{values:?}", violation.relation);
    }

    /// Fisher-Yates permutation driven by a generated seed.
    fn permute<T: Clone>(items: &[T], mut seed: u64) -> Vec<T> {
        let mut permuted = items.to_vec();
        for index in (1..permuted.len()).rev() {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let pick = usize::try_from(seed >> 33).expect("fits") % (index + 1);
            permuted.swap(index, pick);
        }
        permuted
    }

    fn root_rounds(report: &analysis::AnalysisReport) -> BTreeMap<(String, Vec<i64>), u32> {
        report
            .violations
            .iter()
            .map(|violation| {
                let key = (violation.relation.clone(), ints(violation.values.as_deref().expect("disclosed")));
                let round = match violation.explanation.steps.first().map(|step| &step.derivation) {
                    Some(analysis::Derivation::Rule { round, .. }) => *round,
                    other => panic!("violation root must be derived, got {other:?}"),
                };
                (key, round)
            })
            .collect()
    }

    fn graph() -> impl Strategy<Value = (Vec<Pair>, Vec<Option<i64>>, u64)> {
        (1_i64..10).prop_flat_map(|nodes| {
            let endpoint = proptest::option::weighted(0.92, 0..nodes);
            (
                proptest::collection::vec((endpoint.clone(), endpoint.clone()), 0..36),
                proptest::collection::vec(endpoint, 0..4),
                any::<u64>(),
            )
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 96, failure_persistence: None, ..ProptestConfig::default() })]

        #[test]
        fn fixpoint_matches_graph_reference((pairs, failed, _seed) in graph()) {
            let report = analyze(&pairs, &failed, limits());
            prop_assert!(report.outcome.is_complete());
            prop_assert_eq!(derived(&report), reference(&pairs, &failed));
            let listed = u64::try_from(report.violations.len()).expect("fits");
            prop_assert_eq!(report.violation_count, listed);
            for violation in &report.violations {
                check_witness(violation, &pairs, &failed);
            }
        }

        #[test]
        fn reordered_records_derive_the_same_conclusions((pairs, failed, seed) in graph()) {
            let report = analyze(&pairs, &failed, limits());
            let reordered = analyze(&permute(&pairs, seed), &permute(&failed, seed.rotate_left(17)), limits());
            prop_assert_eq!(derived(&report), derived(&reordered));
            prop_assert_eq!(root_rounds(&report), root_rounds(&reordered), "witness height is order independent");
            prop_assert_eq!(analyze(&pairs, &failed, limits()), report, "same input, same report");
        }

        #[test]
        fn edits_and_deletes_remove_unsupported_conclusions((pairs, failed, seed) in graph()) {
            prop_assume!(!pairs.is_empty());
            let index = usize::try_from(seed % pairs.len() as u64).expect("fits");
            let mut deleted = pairs.clone();
            deleted.remove(index);
            prop_assert_eq!(derived(&analyze(&deleted, &failed, limits())), reference(&deleted, &failed));
            let mut edited = pairs.clone();
            edited[index].1 = edited[index].1.map(|to| to.wrapping_add(1));
            prop_assert_eq!(derived(&analyze(&edited, &failed, limits())), reference(&edited, &failed));
        }

        #[test]
        fn derived_tuple_bound_is_exact((pairs, failed, _seed) in graph()) {
            let total: u64 = reference(&pairs, &failed).values().map(|tuples| tuples.len() as u64).sum();
            let mut limits = limits();
            limits.max_derived_tuples = total;
            prop_assert!(analyze(&pairs, &failed, limits).outcome.is_complete());
            prop_assume!(total > 0);
            limits.max_derived_tuples = total - 1;
            let report = analyze(&pairs, &failed, limits);
            let is_exhausted = matches!(
                report.outcome,
                analysis::Outcome::Exhausted { resource: analysis::Resource::DerivedTuples, .. }
            );
            prop_assert!(is_exhausted);
            prop_assert!(report.violations.is_empty());
        }
    }

    #[test]
    fn removing_one_of_several_supporting_paths_keeps_the_conclusion() {
        let diamond = [(Some(1), Some(2)), (Some(1), Some(3)), (Some(2), Some(4)), (Some(3), Some(4))];
        let has_reach = |pairs: &[Pair]| derived(&analyze(pairs, &[], limits()))[REACH].contains(&vec![1, 4]);
        assert!(has_reach(&diamond));
        let one_path = [diamond[1], diamond[2], diamond[3]];
        assert!(has_reach(&one_path), "another path still supports the conclusion");
        let no_path = [diamond[2], diamond[3]];
        assert!(!has_reach(&no_path), "fresh evaluation drops the unsupported conclusion");
    }

    #[test]
    fn duplicate_derivations_and_occurrences_yield_one_tuple() {
        let duplicated = [(Some(1), Some(2)), (Some(1), Some(2)), (Some(2), Some(1)), (Some(2), Some(1))];
        let report = analyze(&duplicated, &[], limits());
        assert_eq!(derived(&report), reference(&duplicated, &[]));
        let reach = &derived(&report)[REACH];
        assert_eq!(reach.len(), 4);
        assert_eq!(report.stats.input_facts, 4, "every occurrence is admitted");
    }
}
