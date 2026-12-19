//! Differential check against an independent bounded reference implementation.
//!
//! The reference computes the same recursive closure with a plain set fixpoint over the
//! adjacency list, without sharing any code with the evaluator (no joins, no semi-naive
//! rounds, no witnesses). Graphs are generated here at test time.

use super::*;

/// Deterministic 32-bit linear congruential generator; the test owns its data.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    fn below(&mut self, bound: u64) -> u64 {
        let bound = bound.max(1);
        self.next() % bound
    }
}

/// Nodes that lie on a cycle: a node reaches itself by at least one edge.
fn reference_cycle_members(nodes: usize, pairs: &[(u64, u64)]) -> Vec<i64> {
    let mut members = Vec::new();
    for start in 0..nodes as u64 {
        let mut seen = vec![false; nodes];
        let mut frontier = vec![start];
        let mut found = false;
        while let Some(current) = frontier.pop() {
            for (from, to) in pairs {
                if *from != current {
                    continue;
                }
                if *to == start {
                    found = true;
                    break;
                }
                let index = usize::try_from(*to).expect("node index fits");
                if !seen.get(index).copied().unwrap_or(true) {
                    if let Some(slot) = seen.get_mut(index) {
                        *slot = true;
                    }
                    frontier.push(*to);
                }
            }
            if found {
                break;
            }
        }
        if found {
            members.push(i64::try_from(start).expect("node fits i64"));
        }
    }
    members
}

fn generated_pairs(seed: u64, nodes: usize) -> Vec<(Option<i64>, Option<i64>, u64, u64)> {
    let mut rng = Lcg(seed);
    let edge_count = rng.below(u64::try_from(nodes * 2).expect("edge budget fits")) + 1;
    let mut pairs = Vec::new();
    for _ in 0..edge_count {
        let from = rng.below(u64::try_from(nodes).expect("node budget fits"));
        let to = rng.below(u64::try_from(nodes).expect("node budget fits"));
        pairs.push((
            Some(i64::try_from(from).expect("node fits")),
            Some(i64::try_from(to).expect("node fits")),
            from,
            to,
        ));
    }
    pairs
}

fn reported_cycles(report: &AnalysisReport) -> Vec<i64> {
    assert!(
        matches!(report.outcome, Outcome::NoViolations | Outcome::Violations),
        "generated graphs stay in budget, got {:?}",
        report.outcome
    );
    let mut reported = report
        .violations
        .iter()
        .filter(|violation| violation.relation == CYCLE)
        .map(|violation| {
            let values = violation.values.as_ref().expect("values included");
            match values.first() {
                Some(Value::Int(value)) => *value,
                other => panic!("cycle members are integers, got {other:?}"),
            }
        })
        .collect::<Vec<_>>();
    reported.sort_unstable();
    reported
}

#[test]
fn recursive_closure_matches_an_independent_reference_implementation() {
    let program = closure_program();
    let mut checked = 0_usize;
    for seed in 0..48_u64 {
        for nodes in [2_usize, 3, 5, 7] {
            let pairs = generated_pairs(seed.wrapping_mul(31).wrapping_add(nodes as u64), nodes);
            let relation = edges(
                &pairs
                    .iter()
                    .map(|(from, to, _, _)| (*from, *to))
                    .collect::<Vec<_>>(),
            );
            let mut expected = pairs
                .iter()
                .map(|(_, _, from, to)| (*from, *to))
                .collect::<Vec<_>>();
            expected.sort_unstable();
            let mut expected_cycles = reference_cycle_members(nodes, &expected);
            expected_cycles.sort_unstable();

            let report = analyze(Request {
                program: &program,
                revisions: &revisions(),
                inputs: &complete(relation),
                limits: Limits::standard(),
                disclosure: Disclosure::Included,
            });
            assert_eq!(
                reported_cycles(&report),
                expected_cycles,
                "seed {seed} nodes {nodes} edges {expected:?}"
            );
            checked = checked.saturating_add(1);
        }
    }
    assert_eq!(checked, 48 * 4, "every generated graph is compared");
}

#[test]
fn reference_agrees_on_shared_dependencies_and_parallel_cycles() {
    // Two cycles sharing an edge, plus a dangling tail that must never be reported.
    let pairs = [(0_i64, 1), (1, 2), (2, 0), (2, 3), (3, 4), (4, 2), (4, 5)];
    let relation = edges(
        &pairs
            .iter()
            .map(|(from, to)| (Some(*from), Some(*to)))
            .collect::<Vec<_>>(),
    );
    let expected = reference_cycle_members(
        6,
        &pairs
            .iter()
            .map(|(from, to)| (*from as u64, *to as u64))
            .collect::<Vec<_>>(),
    );
    let report = analyze(Request {
        program: &closure_program(),
        revisions: &revisions(),
        inputs: &complete(relation),
        limits: Limits::standard(),
        disclosure: Disclosure::Included,
    });
    assert_eq!(reported_cycles(&report), expected);
    assert_eq!(expected, vec![0, 1, 2, 3, 4]);
}
