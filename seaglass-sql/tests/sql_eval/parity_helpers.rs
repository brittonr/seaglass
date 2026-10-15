// Helpers for the SQL-eval engine parity rail.

fn register_tables(
    engine: &mut dyn SqlEngine,
    fixture_dir: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    for &table_name in TABLE_NAMES {
        let path = fixture_dir.join(format!("{table_name}.csv"));
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("read {}: {error}", path.display()))?;
        let dataframe = seaglass_data_io::csv::read_csv_to_dataframe(&text)
            .map_err(|error| format!("parse csv {}: {error}", path.display()))?;
        engine
            .register_table(table_name, &dataframe)
            .map_err(|error| format!("register table {table_name}: {error}"))?;
    }
    Ok(())
}

fn load_questions(path: &std::path::Path) -> Result<Vec<Question>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("read {}: {error}", path.display()))?;
    let mut questions = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let line_number = index
            .checked_add(1)
            .ok_or_else(|| "question line index overflow".to_string())?;
        let value: serde_json::Value = serde_json::from_str(line)
            .map_err(|error| format!("parse {} line {line_number}: {error}", path.display()))?;
        let id = value["id"]
            .as_str()
            .ok_or_else(|| format!("{} line {line_number} missing id", path.display()))?
            .to_string();
        let gold_sql = value["gold_sql"]
            .as_str()
            .ok_or_else(|| format!("{id} missing gold_sql"))?
            .to_string();
        let expected_answer = value.get("expected_answer").cloned().unwrap_or_default();
        questions.push(Question {
            id,
            gold_sql,
            expected_answer,
        });
    }
    if questions.is_empty() {
        return Err("no questions parsed from questions.jsonl".to_string());
    }
    Ok(questions)
}

fn run_case(engine: &mut dyn SqlEngine, question: &Question) -> Result<CaseOutcome, String> {
    let actual = match engine.execute_sql(&question.gold_sql) {
        Ok(dataframe) => dataframe,
        Err(error) => return Ok(CaseOutcome::Error(error.to_string())),
    };
    let rows = frame_to_rows(&actual)?;
    compare_scalar_answer(&rows, &question.expected_answer)
}

fn compare_scalar_answer(
    rows: &[Vec<String>],
    expected: &serde_json::Value,
) -> Result<CaseOutcome, String> {
    if rows.len() != 1 {
        if let Some(repeated) = all_cells_equal(rows) {
            return Ok(CaseOutcome::Mismatch(format!(
                "aggregate returned {} rows each '{}'; expected a single scalar row",
                rows.len(),
                repeated
            )));
        }
        return Ok(CaseOutcome::Mismatch(format!(
            "expected a single-row answer, got {} rows",
            rows.len()
        )));
    }
    let Some(row) = rows.first() else {
        return Ok(CaseOutcome::Mismatch("expected a scalar row".to_string()));
    };
    if row.len() != 1 {
        return Ok(CaseOutcome::Mismatch(format!(
            "expected a single-column answer, got {} columns",
            row.len()
        )));
    }
    let Some(actual_cell) = row.first() else {
        return Ok(CaseOutcome::Mismatch("expected a scalar cell".to_string()));
    };
    match expected {
        serde_json::Value::Number(number) => compare_numeric_answer(actual_cell, number),
        serde_json::Value::String(expected_text) => {
            if actual_cell == expected_text {
                return Ok(CaseOutcome::Pass(format!("matches '{expected_text}'")));
            }
            Ok(CaseOutcome::Mismatch(format!(
                "'{actual_cell}' != expected '{expected_text}'"
            )))
        }
        serde_json::Value::Bool(expected_flag) => {
            if *actual_cell == expected_flag.to_string() {
                return Ok(CaseOutcome::Pass(format!("matches {expected_flag}")));
            }
            Ok(CaseOutcome::Mismatch(format!(
                "'{actual_cell}' != expected {expected_flag}"
            )))
        }
        serde_json::Value::Null => {
            if actual_cell == "null" {
                return Ok(CaseOutcome::Pass("matches null".to_string()));
            }
            Ok(CaseOutcome::Mismatch(format!(
                "'{actual_cell}' != expected null"
            )))
        }
        other => Ok(CaseOutcome::Mismatch(format!(
            "unsupported expected-answer shape {other}"
        ))),
    }
}

fn compare_numeric_answer(
    actual_cell: &str,
    number: &serde_json::Number,
) -> Result<CaseOutcome, String> {
    let Ok(actual_number) = actual_cell.parse::<f64>() else {
        return Ok(CaseOutcome::Mismatch(format!(
            "expected numeric answer, engine returned '{actual_cell}'"
        )));
    };
    let expected_number = number
        .as_f64()
        .ok_or_else(|| format!("expected answer {number} is not representable as f64"))?;
    let tolerance = expected_number
        .abs()
        .mul_add(REL_TOLERANCE, ROUNDING_TOLERANCE_FLOOR);
    if (actual_number - expected_number).abs() <= tolerance {
        return Ok(CaseOutcome::Pass(format!(
            "{actual_cell} within tolerance of {expected_number}"
        )));
    }
    Ok(CaseOutcome::Mismatch(format!(
        "'{actual_cell}' != expected {expected_number}"
    )))
}

fn all_cells_equal(rows: &[Vec<String>]) -> Option<String> {
    let first_cell = rows.first()?.first()?;
    if rows
        .iter()
        .any(|row| row.len() != 1 || row.first() != Some(first_cell))
    {
        return None;
    }
    Some(first_cell.clone())
}

fn frame_to_rows(dataframe: &polars::prelude::DataFrame) -> Result<Vec<Vec<String>>, String> {
    let mut rows = Vec::with_capacity(dataframe.height());
    for row_index in 0..dataframe.height() {
        let row = dataframe
            .get_row(row_index)
            .map_err(|error| format!("extract row {row_index}: {error}"))?;
        rows.push(row.0.iter().map(anyvalue_to_string).collect());
    }
    Ok(rows)
}

fn anyvalue_to_string(value: &polars::prelude::AnyValue) -> String {
    match value {
        polars::prelude::AnyValue::Null => "null".to_string(),
        polars::prelude::AnyValue::Boolean(flag) => flag.to_string(),
        polars::prelude::AnyValue::String(text) => text.to_string(),
        polars::prelude::AnyValue::Int64(number) => number.to_string(),
        polars::prelude::AnyValue::Int128(number) => number.to_string(),
        polars::prelude::AnyValue::Int32(number) => number.to_string(),
        polars::prelude::AnyValue::UInt64(number) => number.to_string(),
        polars::prelude::AnyValue::UInt32(number) => number.to_string(),
        polars::prelude::AnyValue::Float64(number) => number.to_string(),
        polars::prelude::AnyValue::Float32(number) => number.to_string(),
        other => format!("{other:?}"),
    }
}
