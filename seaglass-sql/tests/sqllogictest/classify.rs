/// Record classification, support-matrix reconciliation, and outcome
/// reporting for the sqllogictest conformance rail.

const OUTCOME_PASS: &str = "pass";
const OUTCOME_INTENTIONAL_ERROR: &str = "intentional-error";
const OUTCOME_DEFERRED: &str = "deferred";

/// A record that produced zero passes would make the rail's positive evidence
/// vacuous; require at least this many passes across the curated subset.
const MIN_REQUIRED_PASSES: usize = 1;

struct RecordOutcome {
    key: String,
    class: String,
    reason: String,
}

fn record_key(file_name: &str, line: u32) -> String {
    format!("{file_name}:{line}")
}

fn parse_slt_file(
    path: &std::path::Path,
) -> Result<Vec<sqllogictest::parser::Record<SltColumnType>>, Box<dyn std::error::Error>> {
    // Parse the script text rather than using parse_file so that upstream
    // `include` directives stay visible as deferrable records instead of
    // failing resolution at parse time.
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("read {}: {error}", path.display()))?;
    sqllogictest::parser::parse_with_name(&text, path.display().to_string())
        .map_err(|error| format!("parse {}: {error}", path.display()).into())
}

fn deferred(outcomes: &mut Vec<RecordOutcome>, key: &str, reason: String) {
    outcomes.push(RecordOutcome {
        key: key.to_string(),
        class: OUTCOME_DEFERRED.to_string(),
        reason,
    });
}

fn passed(outcomes: &mut Vec<RecordOutcome>, key: &str) {
    outcomes.push(RecordOutcome {
        key: key.to_string(),
        class: OUTCOME_PASS.to_string(),
        reason: String::new(),
    });
}

fn intentional_error(outcomes: &mut Vec<RecordOutcome>, key: &str, engine_error: &str) {
    outcomes.push(RecordOutcome {
        key: key.to_string(),
        class: OUTCOME_INTENTIONAL_ERROR.to_string(),
        reason: truncate_reason(engine_error),
    });
}

/// Execute one parsed record against the engine and append its classification.
/// Failures (real divergences) are returned as Err.
fn classify_record(
    engine: &mut seaglass_sql::engine::WasmEngine,
    file_name: &str,
    record: sqllogictest::parser::Record<SltColumnType>,
    outcomes: &mut Vec<RecordOutcome>,
) -> Result<(), Box<dyn std::error::Error>> {
    match record {
        sqllogictest::parser::Record::Statement {
            loc,
            conditions,
            connection,
            sql,
            expected,
            ..
        } => {
            let key = record_key(file_name, loc.line());
            if let Some(reason) = directive_reason(&conditions, &connection) {
                deferred(outcomes, &key, reason);
                return Ok(());
            }
            classify_statement(engine, &key, &sql, expected, outcomes)
        }
        sqllogictest::parser::Record::Query {
            loc,
            conditions,
            connection,
            sql,
            expected,
            ..
        } => {
            let key = record_key(file_name, loc.line());
            if let Some(reason) = directive_reason(&conditions, &connection) {
                deferred(outcomes, &key, reason);
                return Ok(());
            }
            classify_query(engine, &key, &sql, expected, outcomes)
        }
        sqllogictest::parser::Record::Comment(_) | sqllogictest::parser::Record::Newline => Ok(()),
        other => {
            deferred(
                outcomes,
                &format!("{file_name}:{}", unsupported_record_line(&other)),
                format!(
                    "unsupported record construct: {}",
                    unsupported_record_construct(&other)
                ),
            );
            Ok(())
        }
    }
}

fn unsupported_record_construct(
    record: &sqllogictest::parser::Record<SltColumnType>,
) -> &'static str {
    match record {
        sqllogictest::parser::Record::Include { .. } => "include",
        sqllogictest::parser::Record::System { .. } => "system command",
        sqllogictest::parser::Record::Sleep { .. } => "sleep",
        sqllogictest::parser::Record::Subtest { .. } => "subtest",
        sqllogictest::parser::Record::Halt { .. } => "halt",
        sqllogictest::parser::Record::Control(_) => "control directive",
        sqllogictest::parser::Record::HashThreshold { .. } => "hash-threshold",
        sqllogictest::parser::Record::Condition(_) => "condition directive",
        sqllogictest::parser::Record::Connection(_) => "connection directive",
        sqllogictest::parser::Record::Let { .. } => "let binding",
        _ => "injected or unsupported record kind",
    }
}

fn unsupported_record_line(record: &sqllogictest::parser::Record<SltColumnType>) -> u32 {
    match record {
        sqllogictest::parser::Record::Include { loc, .. }
        | sqllogictest::parser::Record::System { loc, .. }
        | sqllogictest::parser::Record::Sleep { loc, .. }
        | sqllogictest::parser::Record::Subtest { loc, .. }
        | sqllogictest::parser::Record::Halt { loc }
        | sqllogictest::parser::Record::HashThreshold { loc, .. }
        | sqllogictest::parser::Record::Let { loc, .. } => loc.line(),
        _ => 0,
    }
}

fn classify_statement(
    engine: &mut seaglass_sql::engine::WasmEngine,
    key: &str,
    sql: &str,
    expected: sqllogictest::parser::StatementExpect,
    outcomes: &mut Vec<RecordOutcome>,
) -> Result<(), Box<dyn std::error::Error>> {
    match expected {
        sqllogictest::parser::StatementExpect::Ok => match run_statement(engine, sql) {
            StatementResult::Registered | StatementResult::Executed => {
                passed(outcomes, key);
                Ok(())
            }
            StatementResult::UnsupportedSetup(construct) => {
                deferred(
                    outcomes,
                    key,
                    format!("setup construct not supported: {construct}"),
                );
                Ok(())
            }
            StatementResult::EngineError(text) => match dialect_gap_reason(&text) {
                Some(reason) => {
                    deferred(outcomes, key, reason);
                    Ok(())
                }
                None => Err(format!("{key}: statement failed unexpectedly: {text}").into()),
            },
        },
        sqllogictest::parser::StatementExpect::Count(_) => {
            deferred(
                outcomes,
                key,
                "statement count expectation unsupported".to_string(),
            );
            Ok(())
        }
        sqllogictest::parser::StatementExpect::Error(expected_error) => {
            let expected_hint = expected_error.to_string();
            match run_statement(engine, sql) {
                StatementResult::EngineError(actual) => {
                    if expected_error_matches(&expected_error, &expected_hint, &actual) {
                        intentional_error(outcomes, key, &actual);
                        return Ok(());
                    }
                    match dialect_gap_reason(&actual) {
                        Some(reason) => {
                            deferred(
                                outcomes,
                                key,
                                format!("expected upstream error but hit dialect gap: {reason}"),
                            );
                            Ok(())
                        }
                        None => Err(format!(
                            "{key}: expected-error record failed for an unrelated reason \
                             (expected hint: {expected_hint:?}; actual: {actual})"
                        )
                        .into()),
                    }
                }
                other => Err(format!(
                    "{key}: expected-error record did not fail (outcome: {other:?})"
                )
                .into()),
            }
        }
    }
}

fn classify_query(
    engine: &mut seaglass_sql::engine::WasmEngine,
    key: &str,
    sql: &str,
    expected: sqllogictest::parser::QueryExpect<SltColumnType>,
    outcomes: &mut Vec<RecordOutcome>,
) -> Result<(), Box<dyn std::error::Error>> {
    let expected_results = match expected {
        sqllogictest::parser::QueryExpect::Results {
            types,
            sort_mode,
            result_mode,
            results,
            ..
        } => {
            if result_mode.is_some() {
                deferred(
                    outcomes,
                    key,
                    "result mode directive unsupported".to_string(),
                );
                return Ok(());
            }
            ExpectedResults {
                types,
                sort_mode: sort_mode.unwrap_or(sqllogictest::SortMode::NoSort),
                lines: results,
            }
        }
        sqllogictest::parser::QueryExpect::Error(expected_error) => {
            let expected_hint = expected_error.to_string();
            return match engine.execute_sql(sql) {
                Err(engine_error) => {
                    let actual = engine_error.to_string();
                    if expected_error_matches(&expected_error, &expected_hint, &actual) {
                        intentional_error(outcomes, key, &actual);
                        return Ok(());
                    }
                    match dialect_gap_reason(&actual) {
                        Some(reason) => {
                            deferred(
                                outcomes,
                                key,
                                format!("expected upstream error but hit dialect gap: {reason}"),
                            );
                            Ok(())
                        }
                        None => Err(format!(
                            "{key}: expected-error query failed for an unrelated reason \
                             (expected hint: {expected_hint:?}; actual: {actual})"
                        )
                        .into()),
                    }
                }
                Ok(_) => Err(format!("{key}: expected-error query unexpectedly succeeded").into()),
            };
        }
    };

    if is_unsupported_setup(sql) {
        let construct = sql.split_whitespace().next().unwrap_or("setup").to_string();
        deferred(
            outcomes,
            key,
            format!("setup construct not supported: {construct}"),
        );
        return Ok(());
    }

    let dataframe = match engine.execute_sql(sql) {
        Ok(frame) => frame,
        Err(engine_error) => {
            let text = engine_error.to_string();
            return match dialect_gap_reason(&text) {
                Some(reason) => {
                    deferred(outcomes, key, reason);
                    Ok(())
                }
                None => Err(format!("{key}: query failed unexpectedly: {text}").into()),
            };
        }
    };

    let actual_codes = frame_type_codes(&dataframe)?;
    for (index, declared) in expected_results.types.iter().enumerate() {
        if *declared == SltColumnType::Any {
            continue;
        }
        let Some(actual) = actual_codes.get(index) else {
            return Err(format!(
                "{key}: query returned {} columns but {} type codes were declared",
                actual_codes.len(),
                expected_results.types.len()
            )
            .into());
        };
        // An all-NULL column of Polars' Null type carries no type to compare.
        if actual != declared && *actual != SltColumnType::Any {
            return Err(format!(
                "{key}: type-code mismatch at column {index}: declared '{}' but engine returned '{}'",
                declared.to_char(),
                actual.to_char()
            )
            .into());
        }
    }

    let mut actual_lines = frame_to_slt_lines(&dataframe)?;
    let mut expected_lines = expected_results.lines.clone();
    if expected_results.sort_mode == sqllogictest::SortMode::RowSort {
        actual_lines = rowsort(actual_lines);
        expected_lines = rowsort(expected_lines);
    }

    if actual_lines != expected_lines {
        let diff_index = first_diff_index(&expected_lines, &actual_lines);
        return Err(format!(
            "{key}: result divergence at row {diff_index}: expected {:?} got {:?}",
            expected_lines.get(diff_index),
            actual_lines.get(diff_index),
        )
        .into());
    }
    passed(outcomes, key);
    Ok(())
}

struct ExpectedResults {
    types: Vec<SltColumnType>,
    sort_mode: sqllogictest::SortMode,
    lines: Vec<String>,
}

fn first_diff_index(expected: &[String], actual: &[String]) -> usize {
    expected
        .iter()
        .zip(actual.iter())
        .position(|(want, got)| want != got)
        .unwrap_or_else(|| expected.len().min(actual.len()))
}

#[derive(Debug)]
enum StatementResult {
    Registered,
    Executed,
    UnsupportedSetup(String),
    EngineError(String),
}

thread_local! {
    /// Tables the rail declared, so INSERTs can append rows and re-register them.
    static RAIL_TABLES: std::cell::RefCell<std::collections::HashMap<String, ParsedValuesTable>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

fn register_rail_table(engine: &mut seaglass_sql::engine::WasmEngine, table: ParsedValuesTable) -> StatementResult {
    match build_values_table(&table) {
        Ok(dataframe) => match engine.register_table(&table.name, &dataframe) {
            Ok(()) => {
                RAIL_TABLES.with(|tables| tables.borrow_mut().insert(table.name.to_lowercase(), table));
                StatementResult::Registered
            }
            Err(error) => StatementResult::EngineError(error.to_string()),
        },
        Err(error) => StatementResult::EngineError(error),
    }
}

fn run_statement(engine: &mut seaglass_sql::engine::WasmEngine, sql: &str) -> StatementResult {
    if let Some(parsed) = parse_create_table_as_values(sql) {
        return match parsed {
            Ok(table) => register_rail_table(engine, table),
            Err(reason) => StatementResult::UnsupportedSetup(reason),
        };
    }
    if let Some(parsed) = parse_insert_values(sql) {
        let (name, rows) = match parsed {
            Ok(insert) => insert,
            Err(reason) => return StatementResult::UnsupportedSetup(reason),
        };
        let Some(mut table) = RAIL_TABLES.with(|tables| tables.borrow_mut().remove(&name.to_lowercase())) else {
            return StatementResult::UnsupportedSetup(format!("insert into undeclared table {name}"));
        };
        table.rows.extend(rows);
        return register_rail_table(engine, table);
    }
    if is_unsupported_setup(sql) {
        let construct = sql.split_whitespace().next().unwrap_or("setup").to_string();
        return StatementResult::UnsupportedSetup(construct);
    }
    match engine.execute_sql(sql) {
        Ok(_) => StatementResult::Executed,
        Err(error) => StatementResult::EngineError(error.to_string()),
    }
}

fn directive_reason(
    conditions: &[sqllogictest::parser::Condition],
    connection: &sqllogictest::parser::Connection,
) -> Option<String> {
    if !conditions.is_empty() {
        return Some("condition directive unsupported".to_string());
    }
    if !matches!(connection, sqllogictest::parser::Connection::Default) {
        return Some("named connection unsupported".to_string());
    }
    None
}

/// Reconcile observed outcomes against the checked-in matrix, or rewrite the
/// matrix when `write_mode` is set (SEAGLASS_SQLLOGICTEST_WRITE_MATRIX=1).
fn reconcile_or_write_matrix(
    matrix_path: &std::path::Path,
    outcomes: &[RecordOutcome],
    write_mode: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if write_mode {
        write_matrix(matrix_path, outcomes)?;
        println!(
            "sqllogictest: wrote support matrix {}",
            matrix_path.display()
        );
        return Ok(());
    }

    let text = std::fs::read_to_string(matrix_path)
        .map_err(|error| format!("read {}: {error}", matrix_path.display()))?;
    let mut entries = std::collections::BTreeMap::new();
    for line in text.lines() {
        if !line.starts_with("| ") || line.contains("|---") {
            continue;
        }
        if line.starts_with("| record") {
            continue;
        }
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        // "| key | class | reason |" splits into ["", key, class, reason, ""].
        if cells.len() != 5usize {
            return Err(format!("malformed matrix row: {line:?}").into());
        }
        let key = cells[1].to_string();
        if entries
            .insert(key.clone(), (cells[2].to_string(), cells[3].to_string()))
            .is_some()
        {
            return Err(format!("duplicate matrix entry for {key}").into());
        }
    }

    let mut problems = Vec::new();
    let observed: std::collections::BTreeSet<&str> = outcomes
        .iter()
        .map(|outcome| outcome.key.as_str())
        .collect();
    let recorded: std::collections::BTreeSet<&str> = entries.keys().map(String::as_str).collect();

    for outcome in outcomes {
        match entries.get(&outcome.key) {
            None => problems.push(format!(
                "unclassified record missing from matrix: {}",
                outcome.key
            )),
            Some((class, reason)) => {
                if class != &outcome.class {
                    problems.push(format!(
                        "{}: matrix says {class} but rail observed {}",
                        outcome.key, outcome.class
                    ));
                }
                if outcome.class != OUTCOME_PASS && reason.is_empty() {
                    problems.push(format!("{}: non-pass entry lacks a reason", outcome.key));
                }
            }
        }
    }
    for key in recorded.difference(&observed) {
        problems.push(format!("matrix lists unknown or unexecuted record: {key}"));
    }

    if problems.is_empty() {
        println!(
            "sqllogictest: support matrix reconciled ({} classified records)",
            outcomes.len()
        );
        return Ok(());
    }
    Err(format!(
        "{} support-matrix reconciliation problems:\n{}",
        problems.len(),
        problems.join("\n")
    )
    .into())
}

fn write_matrix(
    matrix_path: &std::path::Path,
    outcomes: &[RecordOutcome],
) -> Result<(), Box<dyn std::error::Error>> {
    let mut text = String::from("# Support matrix: DataFusion sqllogictest conformance subset\n\n");
    text.push_str(
        "One row per curated record. Classes: `pass`, `intentional-error`, `deferred`.\n",
    );
    text.push_str("Deferred reasons name the unsupported dialect construct.\n\n");
    text.push_str("| record | class | reason |\n");
    text.push_str("|---|---|---|\n");
    let mut sorted_rows: Vec<&RecordOutcome> = outcomes.iter().collect();
    sorted_rows.sort_by(|a, b| a.key.cmp(&b.key));
    for outcome in sorted_rows {
        text.push_str(&format!(
            "| {} | {} | {} |\n",
            outcome.key, outcome.class, outcome.reason
        ));
    }
    if let Some(parent) = matrix_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(matrix_path, text)?;
    Ok(())
}

fn report_outcomes(outcomes: &[RecordOutcome]) -> Result<(), Box<dyn std::error::Error>> {
    let pass_count = outcomes.iter().filter(|o| o.class == OUTCOME_PASS).count();
    let intentional_count = outcomes
        .iter()
        .filter(|o| o.class == OUTCOME_INTENTIONAL_ERROR)
        .count();
    let deferred_count = outcomes
        .iter()
        .filter(|o| o.class == OUTCOME_DEFERRED)
        .count();
    println!(
        "sqllogictest conformance rail: {} pass, {} intentional-error, {} deferred",
        pass_count, intentional_count, deferred_count
    );
    for outcome in outcomes.iter().filter(|o| o.class != OUTCOME_PASS) {
        println!(
            "sqllogictest {}: {} ({})",
            outcome.key, outcome.class, outcome.reason
        );
    }
    if pass_count < MIN_REQUIRED_PASSES {
        return Err(format!(
            "only {pass_count} records passed; conformance evidence would be vacuous"
        )
        .into());
    }
    Ok(())
}

#[cfg(test)]
mod conformance_unit_tests {
    use super::*;

    const TEST_TABLE_SQL: &str = "CREATE TABLE test(int_field INT, bool_field BOOLEAN, \
text_field TEXT) as VALUES (1, true, 'abc'), (2, false, 'def'), (NULL, NULL, NULL)";

    fn fresh_engine() -> seaglass_sql::engine::WasmEngine {
        seaglass_sql::create_engine()
    }

    #[test]
    fn slt_column_type_chars_round_trip_positive_and_negative() {
        assert_eq!(SltColumnType::from_char('I'), Some(SltColumnType::Integer));
        assert_eq!(
            SltColumnType::from_char('R'),
            Some(SltColumnType::FloatingPoint)
        );
        assert_eq!(SltColumnType::from_char('T'), Some(SltColumnType::Text));
        assert_eq!(SltColumnType::from_char('B'), Some(SltColumnType::Boolean));
        assert_eq!(SltColumnType::from_char('?'), Some(SltColumnType::Any));
        assert_eq!(SltColumnType::from_char('X'), None);
        assert_eq!(SltColumnType::Boolean.to_char(), 'B');
    }

    #[test]
    fn rowsort_sorts_lines_lexicographically() {
        let sorted = rowsort(vec!["b".to_string(), "a".to_string(), "c".to_string()]);
        assert_eq!(sorted, vec!["a", "b", "c"]);
    }

    #[test]
    fn wrong_expected_row_is_a_named_divergence() {
        let mut engine = fresh_engine();
        match run_statement(&mut engine, TEST_TABLE_SQL) {
            StatementResult::Registered => {}
            other => panic!("table setup failed: {other:?}"),
        }
        let mut outcomes = Vec::new();
        let parsed = sqllogictest::parser::parse_with_name::<SltColumnType>(
            "query I\nSELECT int_field FROM test ORDER BY int_field;\n----\n1\n2\n99\n",
            "inline",
        )
        .expect("parse inline slt");
        let record = parsed
            .into_iter()
            .find_map(|record| match record {
                sqllogictest::parser::Record::Query { expected, .. } => Some(expected),
                _ => None,
            })
            .expect("query record");
        let error = classify_query(
            &mut engine,
            "test.slt:1",
            "SELECT int_field FROM test",
            record,
            &mut outcomes,
        )
        .expect_err("wrong expected row must fail");
        assert!(
            error.to_string().contains("result divergence"),
            "diagnostic must name the divergence: {error}"
        );
    }

    #[test]
    fn declared_type_code_mismatch_fails_with_named_diagnostic() {
        let mut engine = fresh_engine();
        match run_statement(&mut engine, TEST_TABLE_SQL) {
            StatementResult::Registered => {}
            other => panic!("table setup failed: {other:?}"),
        }
        let mut outcomes = Vec::new();
        let parsed = sqllogictest::parser::parse_with_name::<SltColumnType>(
            "query T\nSELECT int_field FROM test LIMIT 1\n----\n1\n",
            "inline",
        )
        .expect("parse inline slt");
        let (sql_text, expected) = parsed
            .into_iter()
            .find_map(|record| match record {
                sqllogictest::parser::Record::Query { sql, expected, .. } => Some((sql, expected)),
                _ => None,
            })
            .expect("query record");
        let error = classify_query(
            &mut engine,
            "test.slt:1",
            &sql_text,
            expected,
            &mut outcomes,
        )
        .expect_err("declared T with integer column must fail");
        assert!(
            error.to_string().contains("type-code mismatch"),
            "diagnostic must name the type mismatch: {error}"
        );
    }

    #[test]
    fn unrelated_error_failure_is_not_misreported_as_intentional() {
        assert!(error_texts_related(
            "Cannot cast string 'a' to Int64",
            "cast error: cannot cast string literal to integer"
        ));
        assert!(!error_texts_related(
            "Cannot cast string 'a' to value of Int64 type",
            "unrelated engine explosion in planner cache"
        ));
    }

    #[test]
    fn empty_expected_error_accepts_any_engine_failure() {
        use sqllogictest::parser::ExpectedError;
        assert!(expected_error_matches(
            &ExpectedError::Empty,
            "",
            "anything at all"
        ));
        assert!(!expected_error_matches(
            &ExpectedError::Multiline("specific datafusion wording".to_string()),
            "specific datafusion wording",
            "totally different failure"
        ));
    }

    #[test]
    fn create_table_as_values_parses_and_rejects_invalid_input() {
        let parsed = parse_create_table_as_values(TEST_TABLE_SQL)
            .expect("valid construct must be recognized")
            .expect("valid construct must parse");
        assert_eq!(parsed.name, "test");
        assert_eq!(parsed.columns.len(), 3);
        assert_eq!(parsed.rows.len(), 3);

        assert!(parse_create_table_as_values("SELECT 1").is_none());
        let bad_type = parse_create_table_as_values("CREATE TABLE t(a WEIRDTYPE) as VALUES (1)")
            .expect("construct recognized")
            .expect_err("unknown type token must fail");
        assert!(bad_type.contains("unsupported type token"), "{bad_type}");
    }

    #[test]
    fn duplicate_matrix_entries_fail_reconciliation() {
        let dir = std::env::temp_dir().join(format!("slt-matrix-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let matrix_path = dir.join("SUPPORT_MATRIX.md");
        std::fs::write(
            &matrix_path,
            "| record | class | reason |\n|---|---|---|\n| a.slt:1 | pass | |\n| a.slt:1 | deferred | x |\n",
        )
        .expect("write matrix");
        let outcomes: Vec<RecordOutcome> = vec![RecordOutcome {
            key: "a.slt:1".to_string(),
            class: OUTCOME_PASS.to_string(),
            reason: String::new(),
        }];
        let error = reconcile_or_write_matrix(&matrix_path, &outcomes, false)
            .expect_err("duplicate entries must fail");
        assert!(
            error.to_string().contains("duplicate matrix entry"),
            "{error}"
        );
        std::fs::remove_dir_all(&dir).expect("remove temp matrix dir");
    }

    #[test]
    fn unknown_matrix_entry_fails_reconciliation() {
        let dir =
            std::env::temp_dir().join(format!("slt-matrix-test-extra-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let matrix_path = dir.join("SUPPORT_MATRIX.md");
        std::fs::write(
            &matrix_path,
            "| record | class | reason |\n|---|---|---|\n| a.slt:1 | pass | |\n| ghost.slt:9 | deferred | phantom |\n",
        )
        .expect("write matrix");
        let outcomes: Vec<RecordOutcome> = vec![RecordOutcome {
            key: "a.slt:1".to_string(),
            class: OUTCOME_PASS.to_string(),
            reason: String::new(),
        }];
        let error = reconcile_or_write_matrix(&matrix_path, &outcomes, false)
            .expect_err("unknown matrix entry must fail");
        assert!(
            error.to_string().contains("unknown or unexecuted record"),
            "{error}"
        );
        std::fs::remove_dir_all(&dir).expect("remove temp matrix dir");
    }
}
