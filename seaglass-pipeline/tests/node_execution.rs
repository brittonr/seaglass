#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_pipeline::executor::node_execution::{
    compute_cache_strategy, compute_skip_decision, CacheStrategy, SkipDecisionInput, SkipReason,
};

// --- compute_skip_decision ---

#[test]
fn skip_dry_run_last_node() {
    let result = compute_skip_decision(SkipDecisionInput {
        is_node_dirty: true,
        last_input_hash: None,
        current_input_hash: 42,
        is_last_node: true,
        is_dry_run: true,
    });
    assert_eq!(result, Some(SkipReason::DryRunLastNode));
}

#[test]
fn skip_dry_run_last_node_overrides_dirty() {
    // Even if node is dirty, dry run on last node skips
    let result = compute_skip_decision(SkipDecisionInput {
        is_node_dirty: true,
        last_input_hash: Some(99),
        current_input_hash: 42,
        is_last_node: true,
        is_dry_run: true,
    });
    assert_eq!(result, Some(SkipReason::DryRunLastNode));
}

#[test]
fn skip_clean_node_same_hash() {
    let result = compute_skip_decision(SkipDecisionInput {
        is_node_dirty: false,
        last_input_hash: Some(42),
        current_input_hash: 42,
        is_last_node: false,
        is_dry_run: false,
    });
    assert_eq!(result, Some(SkipReason::NotDirtyAndInputUnchanged));
}

#[test]
fn no_skip_dirty_node() {
    let result = compute_skip_decision(SkipDecisionInput {
        is_node_dirty: true,
        last_input_hash: Some(42),
        current_input_hash: 42,
        is_last_node: false,
        is_dry_run: false,
    });
    assert_eq!(result, None);
}

#[test]
fn no_skip_clean_node_different_hash() {
    let result = compute_skip_decision(SkipDecisionInput {
        is_node_dirty: false,
        last_input_hash: Some(42),
        current_input_hash: 99,
        is_last_node: false,
        is_dry_run: false,
    });
    assert_eq!(result, None);
}

#[test]
fn no_skip_clean_node_no_previous_hash() {
    let result = compute_skip_decision(SkipDecisionInput {
        is_node_dirty: false,
        last_input_hash: None,
        current_input_hash: 42,
        is_last_node: false,
        is_dry_run: false,
    });
    assert_eq!(result, None);
}

#[test]
fn no_skip_not_last_node_dry_run() {
    // dry_run is true but this is NOT the last node — should not skip
    let result = compute_skip_decision(SkipDecisionInput {
        is_node_dirty: true,
        last_input_hash: None,
        current_input_hash: 42,
        is_last_node: false,
        is_dry_run: true,
    });
    assert_eq!(result, None);
}

#[test]
fn no_skip_not_dry_run_last_node() {
    // last node but NOT dry_run — should not skip for DryRunLastNode
    let result = compute_skip_decision(SkipDecisionInput {
        is_node_dirty: false,
        last_input_hash: Some(42),
        current_input_hash: 42,
        is_last_node: true,
        is_dry_run: false,
    });
    // Could still skip for NotDirtyAndInputUnchanged
    assert_eq!(result, Some(SkipReason::NotDirtyAndInputUnchanged));
}

// --- compute_cache_strategy ---

#[test]
fn cache_strategy_skip_uses_node_output() {
    let skip = Some(SkipReason::NotDirtyAndInputUnchanged);
    assert_eq!(
        compute_cache_strategy(skip.as_ref(), true),
        CacheStrategy::UseNodeOutput
    );
}

#[test]
fn cache_strategy_skip_dry_run_uses_node_output() {
    let skip = Some(SkipReason::DryRunLastNode);
    assert_eq!(
        compute_cache_strategy(skip.as_ref(), true),
        CacheStrategy::UseNodeOutput
    );
}

#[test]
fn cache_strategy_no_skip_cache_enabled_checks_cache() {
    assert_eq!(
        compute_cache_strategy(None, true),
        CacheStrategy::CheckCache
    );
}

#[test]
fn cache_strategy_no_skip_cache_disabled_processes() {
    assert_eq!(
        compute_cache_strategy(None, false),
        CacheStrategy::ProcessNode
    );
}

#[test]
fn cache_strategy_skip_ignores_cache_flag() {
    // Even with cache disabled, skip decision takes precedence
    let skip = Some(SkipReason::NotDirtyAndInputUnchanged);
    assert_eq!(
        compute_cache_strategy(skip.as_ref(), false),
        CacheStrategy::UseNodeOutput
    );
}
