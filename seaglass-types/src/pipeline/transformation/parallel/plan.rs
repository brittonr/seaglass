//! Pure planner for safe parallel transformation groups within one node.
//!
//! This module does not execute transformations. It only groups explicit
//! transformation facts into deterministic sequential/parallel plans and records
//! downgrade diagnostics when safety cannot be proven.

use crate::pipeline::OutputMode;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Caller-owned feature flag for parallel transform planning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParallelTransformOptions {
    pub enable_parallel: bool,
}

impl ParallelTransformOptions {
    pub const fn disabled() -> Self {
        Self {
            enable_parallel: false,
        }
    }

    pub const fn enabled() -> Self {
        Self {
            enable_parallel: true,
        }
    }
}

/// Safety metadata supplied by a transform registry or adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParallelSafety {
    ProvenIndependent,
    SequentialOnly,
    Unknown,
}

/// Pure transformation fact used by the planner.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransformParallelFacts {
    pub transform_id: String,
    pub order: u32,
    pub enabled: bool,
    pub safety: ParallelSafety,
    pub required_columns: Vec<String>,
    pub produced_columns: Vec<String>,
    pub output_mode: OutputMode,
    pub validation_coupled: bool,
    pub ordering_barrier: bool,
}

/// Planned execution disposition for one group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParallelTransformGroupKind {
    Parallel,
    Sequential,
    Disabled,
    Downgraded,
}

/// Structured reason a transform could not be planned in parallel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParallelTransformDowngradeReason {
    ParallelDisabled,
    DisabledTransform,
    SequentialOnly,
    UnknownSafety,
    ValidationCoupled,
    OrderingBarrier,
    SameColumnWrite,
    DependsOnProducedColumn,
    OutputModeConflict,
}

/// One deterministic transform group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParallelTransformGroup {
    pub kind: ParallelTransformGroupKind,
    pub transform_ids: Vec<String>,
    pub downgrade_reasons: Vec<ParallelTransformDowngradeReason>,
}

fn has_custom_output_mode(facts: &TransformParallelFacts) -> bool {
    !matches!(facts.output_mode, OutputMode::Replace)
}

fn normalize_columns(columns: &[String]) -> BTreeSet<String> {
    columns
        .iter()
        .filter_map(|column| {
            let trimmed = column.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        })
        .collect()
}

fn singleton_group(
    facts: &TransformParallelFacts,
    kind: ParallelTransformGroupKind,
    reason: ParallelTransformDowngradeReason,
) -> ParallelTransformGroup {
    ParallelTransformGroup {
        kind,
        transform_ids: vec![facts.transform_id.clone()],
        downgrade_reasons: vec![reason],
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "parallel safety is exhaustive so new safety states require an explicit downgrade policy"
    )
)]
const fn standalone_reason(
    facts: &TransformParallelFacts,
) -> Option<ParallelTransformDowngradeReason> {
    if !facts.enabled {
        return Some(ParallelTransformDowngradeReason::DisabledTransform);
    }

    if facts.ordering_barrier {
        return Some(ParallelTransformDowngradeReason::OrderingBarrier);
    }

    if facts.validation_coupled {
        return Some(ParallelTransformDowngradeReason::ValidationCoupled);
    }

    match facts.safety {
        ParallelSafety::ProvenIndependent => None,
        ParallelSafety::SequentialOnly => Some(ParallelTransformDowngradeReason::SequentialOnly),
        ParallelSafety::Unknown => Some(ParallelTransformDowngradeReason::UnknownSafety),
    }
}

fn group_conflict_reason(
    group: &[TransformParallelFacts],
    candidate: &TransformParallelFacts,
) -> Option<ParallelTransformDowngradeReason> {
    let candidate_outputs = normalize_columns(&candidate.produced_columns);
    let candidate_inputs = normalize_columns(&candidate.required_columns);
    let candidate_has_custom_output = has_custom_output_mode(candidate);

    for existing in group {
        let existing_outputs = normalize_columns(&existing.produced_columns);
        if !existing_outputs.is_disjoint(&candidate_outputs) {
            return Some(ParallelTransformDowngradeReason::SameColumnWrite);
        }

        if !existing_outputs.is_disjoint(&candidate_inputs) {
            return Some(ParallelTransformDowngradeReason::DependsOnProducedColumn);
        }

        if has_custom_output_mode(existing) && candidate_has_custom_output {
            return Some(ParallelTransformDowngradeReason::OutputModeConflict);
        }
    }

    None
}

const fn group_kind(group_len: usize) -> ParallelTransformGroupKind {
    if group_len > 1 {
        ParallelTransformGroupKind::Parallel
    } else {
        ParallelTransformGroupKind::Sequential
    }
}

fn finish_group(group: &mut Vec<TransformParallelFacts>) -> Option<ParallelTransformGroup> {
    if group.is_empty() {
        return None;
    }

    let transform_ids = group
        .iter()
        .map(|facts| facts.transform_id.clone())
        .collect::<Vec<_>>();
    let kind = group_kind(group.len());
    group.clear();

    Some(ParallelTransformGroup {
        kind,
        transform_ids,
        downgrade_reasons: Vec::new(),
    })
}

/// Build deterministic groups from explicit transformation facts.
pub fn plan_parallel_transform_groups(
    transforms: &[TransformParallelFacts],
    options: ParallelTransformOptions,
) -> Vec<ParallelTransformGroup> {
    let mut ordered = transforms.to_vec();
    ordered.sort_by(|left, right| {
        left.order
            .cmp(&right.order)
            .then_with(|| left.transform_id.cmp(&right.transform_id))
    });

    let mut groups = Vec::new();
    let mut current_parallel = Vec::new();

    for transform in ordered {
        if !options.enable_parallel {
            if let Some(group) = finish_group(&mut current_parallel) {
                groups.push(group);
            }
            groups.push(singleton_group(
                &transform,
                ParallelTransformGroupKind::Sequential,
                ParallelTransformDowngradeReason::ParallelDisabled,
            ));
            continue;
        }

        if let Some(reason) = standalone_reason(&transform) {
            if let Some(group) = finish_group(&mut current_parallel) {
                groups.push(group);
            }
            let kind = if reason == ParallelTransformDowngradeReason::DisabledTransform {
                ParallelTransformGroupKind::Disabled
            } else {
                ParallelTransformGroupKind::Downgraded
            };
            groups.push(singleton_group(&transform, kind, reason));
            continue;
        }

        if let Some(reason) = group_conflict_reason(&current_parallel, &transform) {
            if let Some(group) = finish_group(&mut current_parallel) {
                groups.push(group);
            }
            groups.push(singleton_group(
                &transform,
                ParallelTransformGroupKind::Downgraded,
                reason,
            ));
            continue;
        }

        current_parallel.push(transform);
    }

    if let Some(group) = finish_group(&mut current_parallel) {
        groups.push(group);
    }

    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST_ORDER: u32 = 1;
    const SECOND_ORDER: u32 = 2;
    const THIRD_ORDER: u32 = 3;
    const FIRST_ID: &str = "trim-name";
    const SECOND_ID: &str = "uppercase-city";
    const THIRD_ID: &str = "derive-total";
    const DISABLED_ID: &str = "disabled-transform";
    const UNKNOWN_ID: &str = "unknown-transform";
    const VALIDATION_ID: &str = "validation-transform";
    const BARRIER_ID: &str = "barrier-transform";
    const CUSTOMER_COLUMN: &str = "customer";
    const CITY_COLUMN: &str = "city";
    const TOTAL_COLUMN: &str = "total";

    fn facts(id: &str, order: u32, required: &[&str], produced: &[&str]) -> TransformParallelFacts {
        TransformParallelFacts {
            transform_id: id.to_string(),
            order,
            enabled: true,
            safety: ParallelSafety::ProvenIndependent,
            required_columns: required
                .iter()
                .map(|column| (*column).to_string())
                .collect(),
            produced_columns: produced
                .iter()
                .map(|column| (*column).to_string())
                .collect(),
            output_mode: OutputMode::Replace,
            validation_coupled: false,
            ordering_barrier: false,
        }
    }

    #[test]
    fn independent_column_transforms_plan_as_parallel_group() {
        let transforms = vec![
            facts(
                FIRST_ID,
                FIRST_ORDER,
                &[CUSTOMER_COLUMN],
                &[CUSTOMER_COLUMN],
            ),
            facts(SECOND_ID, SECOND_ORDER, &[CITY_COLUMN], &[CITY_COLUMN]),
        ];

        let groups =
            plan_parallel_transform_groups(&transforms, ParallelTransformOptions::enabled());

        assert_eq!(
            groups,
            vec![ParallelTransformGroup {
                kind: ParallelTransformGroupKind::Parallel,
                transform_ids: vec![FIRST_ID.to_string(), SECOND_ID.to_string()],
                downgrade_reasons: Vec::new(),
            }]
        );
    }

    #[test]
    fn mixed_safe_and_conflicting_transforms_keep_deterministic_order() {
        let transforms = vec![
            facts(SECOND_ID, SECOND_ORDER, &[CITY_COLUMN], &[CITY_COLUMN]),
            facts(
                FIRST_ID,
                FIRST_ORDER,
                &[CUSTOMER_COLUMN],
                &[CUSTOMER_COLUMN],
            ),
            facts(THIRD_ID, THIRD_ORDER, &[CUSTOMER_COLUMN], &[TOTAL_COLUMN]),
        ];

        let groups =
            plan_parallel_transform_groups(&transforms, ParallelTransformOptions::enabled());

        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].kind, ParallelTransformGroupKind::Parallel);
        assert_eq!(
            groups[0].transform_ids,
            vec![FIRST_ID.to_string(), SECOND_ID.to_string()]
        );
        assert_eq!(groups[1].kind, ParallelTransformGroupKind::Downgraded);
        assert_eq!(
            groups[1].downgrade_reasons,
            vec![ParallelTransformDowngradeReason::DependsOnProducedColumn]
        );
    }

    #[test]
    fn default_off_options_make_every_transform_sequential() {
        let transforms = vec![
            facts(
                FIRST_ID,
                FIRST_ORDER,
                &[CUSTOMER_COLUMN],
                &[CUSTOMER_COLUMN],
            ),
            facts(SECOND_ID, SECOND_ORDER, &[CITY_COLUMN], &[CITY_COLUMN]),
        ];

        let groups =
            plan_parallel_transform_groups(&transforms, ParallelTransformOptions::disabled());

        assert_eq!(groups.len(), 2);
        assert!(groups
            .iter()
            .all(|group| group.kind == ParallelTransformGroupKind::Sequential));
        assert!(groups.iter().all(|group| group.downgrade_reasons
            == vec![ParallelTransformDowngradeReason::ParallelDisabled]));
    }

    #[test]
    fn unsafe_unknown_validation_barrier_and_disabled_transforms_downgrade() {
        let mut sequential = facts(
            FIRST_ID,
            FIRST_ORDER,
            &[CUSTOMER_COLUMN],
            &[CUSTOMER_COLUMN],
        );
        sequential.safety = ParallelSafety::SequentialOnly;
        let mut unknown = facts(UNKNOWN_ID, SECOND_ORDER, &[CITY_COLUMN], &[CITY_COLUMN]);
        unknown.safety = ParallelSafety::Unknown;
        let mut validation = facts(VALIDATION_ID, THIRD_ORDER, &[TOTAL_COLUMN], &[TOTAL_COLUMN]);
        validation.validation_coupled = true;
        let mut barrier = facts(BARRIER_ID, THIRD_ORDER, &[TOTAL_COLUMN], &[TOTAL_COLUMN]);
        barrier.ordering_barrier = true;
        let mut disabled = facts(DISABLED_ID, THIRD_ORDER, &[TOTAL_COLUMN], &[TOTAL_COLUMN]);
        disabled.enabled = false;

        let groups = plan_parallel_transform_groups(
            &[sequential, unknown, validation, barrier, disabled],
            ParallelTransformOptions::enabled(),
        );

        assert_eq!(
            groups
                .iter()
                .map(|group| group.downgrade_reasons[0])
                .collect::<Vec<_>>(),
            vec![
                ParallelTransformDowngradeReason::SequentialOnly,
                ParallelTransformDowngradeReason::UnknownSafety,
                ParallelTransformDowngradeReason::OrderingBarrier,
                ParallelTransformDowngradeReason::DisabledTransform,
                ParallelTransformDowngradeReason::ValidationCoupled,
            ]
        );
    }

    #[test]
    fn same_column_writes_and_output_mode_conflicts_downgrade_candidate() {
        let first = facts(
            FIRST_ID,
            FIRST_ORDER,
            &[CUSTOMER_COLUMN],
            &[CUSTOMER_COLUMN],
        );
        let same_write = facts(SECOND_ID, SECOND_ORDER, &[CITY_COLUMN], &[CUSTOMER_COLUMN]);
        let mut first_custom = facts(
            FIRST_ID,
            FIRST_ORDER,
            &[CUSTOMER_COLUMN],
            &[CUSTOMER_COLUMN],
        );
        first_custom.output_mode = OutputMode::NewColumn;
        let mut second_custom = facts(SECOND_ID, SECOND_ORDER, &[CITY_COLUMN], &[CITY_COLUMN]);
        second_custom.output_mode = OutputMode::NewColumn;

        let same_write_groups = plan_parallel_transform_groups(
            &[first, same_write],
            ParallelTransformOptions::enabled(),
        );
        let output_mode_groups = plan_parallel_transform_groups(
            &[first_custom, second_custom],
            ParallelTransformOptions::enabled(),
        );

        assert_eq!(
            same_write_groups[1].downgrade_reasons,
            vec![ParallelTransformDowngradeReason::SameColumnWrite]
        );
        assert_eq!(
            output_mode_groups[1].downgrade_reasons,
            vec![ParallelTransformDowngradeReason::OutputModeConflict]
        );
    }
}
