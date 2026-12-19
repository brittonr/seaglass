pub(super) fn check(input: super::CheckInput) -> super::Result<super::Report> {
    debug_assert!(!super::ALLOWED_COVERAGE_KINDS.is_empty());
    debug_assert!(!super::ALLOWED_OUTCOMES.is_empty());
    debug_assert!(!super::ALLOWED_EXECUTIONS.is_empty());
    debug_assert!(!super::ALLOWED_ORACLE_LEVELS.is_empty());
    debug_assert!(!super::EXECUTED_EXAMPLE_RAILS.is_empty());
    debug_assert!(!input.discovered_paths.is_empty());
    debug_assert!(!input.entries.is_empty());

    let mut seen = super::PathSet::new();
    let mut coverage_kinds = super::PathSet::new();
    let mut execution_kinds = super::PathSet::new();
    let mut oracle_levels = super::PathSet::new();
    let mut outcome_counts = super::OutcomeCounts::from([
        (super::POSITIVE_OUTCOME, 0_usize),
        (super::NEGATIVE_OUTCOME, 0_usize),
        (super::INVENTORY_ONLY_OUTCOME, 0_usize),
    ]);
    let mut oracle_counts = super::OracleCounts::from([
        (super::CONTRACT_ONLY_ORACLE, 0_usize),
        (super::EXPECTED_RUNTIME_FAILURE_ORACLE, 0_usize),
        (super::INVENTORY_ONLY_ORACLE, 0_usize),
        (super::OUTPUT_EXACT_ORACLE, 0_usize),
        (super::RUNTIME_SMOKE_ORACLE, 0_usize),
    ]);
    let mut executed_fixtures = 0_usize;
    let mut expected_runtime_failures = 0_usize;

    for entry in &input.entries {
        entry_fields(entry, &input.discovered_paths)?;
        if !seen.insert(entry.path.clone()) {
            return Err(super::Error::DuplicatePath {
                path: entry.path.clone(),
            });
        }
        coverage_kinds.insert(entry.coverage.clone());
        execution_kinds.insert(entry.execution.clone());
        oracle_levels.insert(entry.oracle_level.clone());
        if let Some(count) = outcome_counts.get_mut(entry.expected_outcome.as_str()) {
            *count += 1;
        }
        if let Some(count) = oracle_counts.get_mut(entry.oracle_level.as_str()) {
            *count += 1;
        }
        if super::EXECUTED_EXAMPLE_RAILS.contains(&entry.execution.as_str()) {
            executed_fixtures += 1;
        }
        if entry.execution == super::EXPECTED_RUNTIME_FAILURE_EXECUTION {
            expected_runtime_failures += 1;
        }
    }

    require_all_fixtures_declared(&input.discovered_paths, &seen)?;
    require_outcome_count(
        &outcome_counts,
        super::POSITIVE_OUTCOME,
        super::Error::MissingPositiveFixture,
    )?;
    require_outcome_count(
        &outcome_counts,
        super::NEGATIVE_OUTCOME,
        super::Error::MissingNegativeFixture,
    )?;
    require_outcome_count(
        &outcome_counts,
        super::INVENTORY_ONLY_OUTCOME,
        super::Error::MissingInventoryOnlyFixture,
    )?;
    if executed_fixtures == 0 {
        return Err(super::Error::MissingExecutedFixture);
    }
    if expected_runtime_failures == 0 {
        return Err(super::Error::MissingExpectedRuntimeFailureFixture);
    }
    if oracle_counts[super::OUTPUT_EXACT_ORACLE] == 0 {
        return Err(super::Error::MissingOutputExactOracle);
    }
    if oracle_counts[super::EXPECTED_RUNTIME_FAILURE_ORACLE] == 0 {
        return Err(super::Error::MissingExpectedRuntimeFailureOracle);
    }

    Ok(super::Report {
        discovered_fixtures: input.discovered_paths.len(),
        manifest_entries: input.entries.len(),
        coverage_kinds: coverage_kinds.len(),
        execution_kinds: execution_kinds.len(),
        positive_fixtures: outcome_counts[super::POSITIVE_OUTCOME],
        negative_fixtures: outcome_counts[super::NEGATIVE_OUTCOME],
        inventory_only_fixtures: outcome_counts[super::INVENTORY_ONLY_OUTCOME],
        executed_fixtures,
        expected_runtime_failures,
        oracle_levels: oracle_levels.len(),
        contract_only_oracles: oracle_counts[super::CONTRACT_ONLY_ORACLE],
        expected_runtime_failure_oracles: oracle_counts[super::EXPECTED_RUNTIME_FAILURE_ORACLE],
        inventory_only_oracles: oracle_counts[super::INVENTORY_ONLY_ORACLE],
        output_exact_oracles: oracle_counts[super::OUTPUT_EXACT_ORACLE],
        runtime_smoke_oracles: oracle_counts[super::RUNTIME_SMOKE_ORACLE],
    })
}

fn require_all_fixtures_declared(
    discovered_paths: &super::PathSet,
    seen: &super::PathSet,
) -> super::Result<()> {
    debug_assert!(!discovered_paths.is_empty());
    debug_assert!(!seen.is_empty());

    for path in discovered_paths {
        if !seen.contains(path) {
            return Err(super::Error::MissingDiscoveredFixture { path: path.clone() });
        }
    }
    Ok(())
}

fn entry_fields(entry: &super::Entry, discovered_paths: &super::PathSet) -> super::Result<()> {
    debug_assert!(!entry.path.is_empty());
    debug_assert!(!entry.coverage.is_empty());
    debug_assert!(!entry.expected_outcome.is_empty());
    debug_assert!(!entry.execution.is_empty());
    debug_assert!(!entry.oracle_level.is_empty());
    debug_assert!(!discovered_paths.is_empty());

    if !discovered_paths.contains(&entry.path) {
        return Err(super::Error::UnknownFixture {
            path: entry.path.clone(),
        });
    }
    if !super::ALLOWED_COVERAGE_KINDS.contains(&entry.coverage.as_str()) {
        return Err(super::Error::UnknownCoverage {
            path: entry.path.clone(),
            coverage: entry.coverage.clone(),
        });
    }
    if !super::ALLOWED_OUTCOMES.contains(&entry.expected_outcome.as_str()) {
        return Err(super::Error::UnknownOutcome {
            path: entry.path.clone(),
            outcome: entry.expected_outcome.clone(),
        });
    }
    if !super::ALLOWED_EXECUTIONS.contains(&entry.execution.as_str()) {
        return Err(super::Error::UnknownExecution {
            path: entry.path.clone(),
            execution: entry.execution.clone(),
        });
    }
    if !super::ALLOWED_ORACLE_LEVELS.contains(&entry.oracle_level.as_str()) {
        return Err(super::Error::UnknownOracleLevel {
            path: entry.path.clone(),
            oracle_level: entry.oracle_level.clone(),
        });
    }
    debug_assert!(!entry.rail.is_empty());
    debug_assert!(!entry.reason.is_empty());
    Ok(())
}

fn require_outcome_count(
    outcome_counts: &super::OutcomeCounts,
    outcome: &'static str,
    error: super::Error,
) -> super::Result<()> {
    debug_assert!(!outcome_counts.is_empty());
    debug_assert!(!outcome.is_empty());

    if outcome_counts[outcome] == 0 {
        return Err(error);
    }
    Ok(())
}
