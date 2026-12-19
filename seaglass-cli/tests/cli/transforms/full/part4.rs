#[test]
fn transform_add_days() {
    let (ok, _content, stderr) = run_transform(
        "date_str\n2024-01-15\n2024-06-30\n",
        vec![
            TransformConfig::with_params("ParseDate", "date_str", &[("format", "%Y-%m-%d")]),
            TransformConfig::with_params("AddDays", "date_str", &[("days", "10")]),
        ],
    );
    assert!(ok, "AddDays: {stderr}");
    // 2024-01-15 + 10 = 2024-01-25 — exact output format depends on engine
}

#[test]
fn transform_subtract_days() {
    let (ok, _content, stderr) = run_transform(
        "date_str\n2024-01-15\n2024-06-30\n",
        vec![
            TransformConfig::with_params("ParseDate", "date_str", &[("format", "%Y-%m-%d")]),
            TransformConfig::with_params("SubtractDays", "date_str", &[("days", "5")]),
        ],
    );
    assert!(ok, "SubtractDays: {stderr}");
}

#[test]
fn transform_date_diff() {
    // DateDiff writes `end_date - start_date` in whole days into the new column.
    let (ok, content, stderr) = run_transform(
        "start_date,end_date\n2024-01-01,2024-01-31\n2024-06-01,2024-06-15\n",
        vec![
            TransformConfig::with_params("ParseDate", "start_date", &[("format", "%Y-%m-%d")]),
            TransformConfig::with_params("ParseDate", "end_date", &[("format", "%Y-%m-%d")]),
            TransformConfig::with_params("DateDiff", "start_date", &[("other_column", "end_date")])
                .custom_column("diff_days"),
        ],
    );
    assert!(ok, "DateDiff: {stderr}");
    assert_eq!(
        content,
        "start_date,end_date,diff_days\n2024-01-01,2024-01-31,30\n2024-06-01,2024-06-15,14\n"
    );
}

#[test]
fn transform_date_diff_reads_iso_text_and_refuses_other_layouts() {
    // `DateDiff` reads ISO 8601 text without `ParseDate`; any other layout fails instead of
    // guessing day-first, which once produced wrong counts with no error.
    let (ok, content, stderr) = run_transform(
        "start_date,end_date\n2024-01-01,2024-01-31\n2024-06-01,2024-06-15\n",
        vec![
            TransformConfig::with_params("DateDiff", "start_date", &[("other_column", "end_date")])
                .custom_column("diff_days"),
        ],
    );
    assert!(ok, "DateDiff on ISO text: {stderr}");
    assert_eq!(
        content,
        "start_date,end_date,diff_days\n2024-01-01,2024-01-31,30\n2024-06-01,2024-06-15,14\n"
    );

    // Space- and T-separated times are accepted, and the time of day is ignored.
    let (ok, content, stderr) = run_transform(
        "start_date,end_date\n2024-01-15 13:45:30,2024-01-16T01:00:00\n",
        vec![
            TransformConfig::with_params("DateDiff", "start_date", &[("other_column", "end_date")])
                .custom_column("diff_days"),
        ],
    );
    assert!(ok, "DateDiff on ISO datetimes: {stderr}");
    assert_eq!(
        content,
        "start_date,end_date,diff_days\n2024-01-15 13:45:30,2024-01-16T01:00:00,1\n"
    );

    let (ok, _content, stderr) = run_transform(
        "start_date,end_date\n01/02/2024,2024-03-01\n",
        vec![
            TransformConfig::with_params("DateDiff", "start_date", &[("other_column", "end_date")]),
        ],
    );
    assert!(!ok, "a non-ISO layout must fail the run: {stderr}");
    assert!(
        stderr.contains("DateDiff reads text only as ISO 8601 dates")
            && stderr.contains("column 'start_date' holds '01/02/2024'"),
        "the failure names the column and the value: {stderr}"
    );

    // A date prefix with trailing text is not ISO either; it must get the DateDiff message,
    // not Polars' generic format-inference failure.
    let (ok, _content, stderr) = run_transform(
        "start_date,end_date\n2024-01-15 garbage,2024-01-16\n",
        vec![
            TransformConfig::with_params("DateDiff", "start_date", &[("other_column", "end_date")]),
        ],
    );
    assert!(!ok, "a malformed ISO date must fail the run: {stderr}");
    assert!(
        stderr.contains("DateDiff reads text only as ISO 8601 dates")
            && stderr.contains("'2024-01-15 garbage'"),
        "the failure names the malformed value: {stderr}"
    );

    // An integer column is not a date either; name the conversion instead of letting Polars
    // guess a date layout from the number's text.
    let (ok, _content, stderr) = run_transform(
        "start_date,end_date\n19737,19738\n",
        vec![
            TransformConfig::with_params("DateDiff", "start_date", &[("other_column", "end_date")]),
        ],
    );
    assert!(!ok, "numeric DateDiff inputs must fail the run: {stderr}");
    assert!(
        stderr.contains("DateDiff needs a date, datetime, or ISO 8601 text column")
            && stderr.contains("convert it first with ParseDate"),
        "the failure names the conversion: {stderr}"
    );
}

#[test]
fn parse_date_names_the_redundant_conversion_on_a_date_column() {
    let (ok, _content, stderr) = run_transform(
        "day\n2024-01-15\n",
        vec![
            TransformConfig::with_params("ParseDate", "day", &[("format", "%Y-%m-%d")]),
            TransformConfig::with_params("ParseDate", "day", &[("format", "%Y-%m-%d")]),
        ],
    );
    assert!(!ok, "a second ParseDate on a date must fail: {stderr}");
    assert!(
        stderr.contains("ParseDate needs a text column")
            && stderr.contains("already holds a date; remove the ParseDate step"),
        "the failure names the redundant step: {stderr}"
    );
}

#[test]
fn format_date_names_the_missing_date_conversion() {
    let (ok, _content, stderr) = run_transform(
        "day\n2024-01-15\n",
        vec![TransformConfig::with_params(
            "FormatDate",
            "day",
            &[("format", "%Y")],
        )],
    );
    assert!(!ok, "FormatDate on text must fail: {stderr}");
    assert!(
        stderr.contains("FormatDate needs a date or datetime column")
            && stderr.contains("convert it first with ParseDate"),
        "the failure names the conversion: {stderr}"
    );
}

#[test]
fn to_date_names_the_redundant_conversion_on_a_date_column() {
    let (ok, _content, stderr) = run_transform(
        "day\n2024-01-15\n",
        vec![
            TransformConfig::with_params("ParseDate", "day", &[("format", "%Y-%m-%d")]),
            TransformConfig::simple("ToDate", "day"),
        ],
    );
    assert!(!ok, "ToDate on a date column must fail: {stderr}");
    assert!(
        stderr.contains("already holds a date; remove the ToDate step"),
        "the failure names the redundant step: {stderr}"
    );
}

#[test]
fn transform_format_date() {
    let (ok, content, stderr) = run_transform(
        "date_str\n2024-01-15\n2024-12-25\n",
        vec![
            TransformConfig::with_params("ParseDate", "date_str", &[("format", "%Y-%m-%d")]),
            TransformConfig::with_params("FormatDate", "date_str", &[("format", "%d/%m/%Y")]),
        ],
    );
    assert!(ok, "FormatDate: {stderr}");
    assert!(
        content.contains("15/01/2024"),
        "reformatted date: {content}"
    );
    assert!(
        content.contains("25/12/2024"),
        "reformatted date: {content}"
    );
}

#[test]
fn transform_to_date() {
    let (ok, _content, stderr) = run_transform(
        "date_str\n2024-01-15\n2024-06-30\n",
        vec![TransformConfig::with_params(
            "ToDate",
            "date_str",
            &[("format", "%Y-%m-%d")],
        )],
    );
    assert!(ok, "ToDate: {stderr}");
}

// ===========================================================================
// SQL query transformation
// ===========================================================================

#[test]
fn transform_sql_query() {
    // SqlQuery uses table name "input" by default (not "df")
    let (ok, content, stderr) = run_transform(
        "name,age,city\nAlice,30,NYC\nBob,25,LA\nCharlie,40,NYC\n",
        vec![TransformConfig::with_params(
            "SqlQuery",
            "_row",
            &[(
                "query",
                "SELECT name, age FROM input WHERE age > 25 ORDER BY age DESC",
            )],
        )],
    );
    assert!(ok, "SqlQuery: {stderr}");
    // Should have Alice(30) and Charlie(40), Bob(25) filtered
    assert!(
        content.contains("Charlie"),
        "Charlie(40) present: {content}"
    );
    assert!(content.contains("Alice"), "Alice(30) present: {content}");
    assert!(!content.contains("Bob"), "Bob(25) filtered: {content}");
}

fn run_sql(input: &str, query: &str) -> String {
    let (ok, content, stderr) = run_transform(
        input,
        vec![TransformConfig::with_params(
            "SqlQuery",
            "_row",
            &[("query", query)],
        )],
    );
    assert!(ok, "{query}: {stderr}");
    content
}

#[test]
fn sql_having_keeps_groups_whose_own_aggregates_pass() {
    // eng: 2 rows summing 190; ops: 1 row; hr: 2 rows summing 110; NULL dept: 1 row.
    let input = "dept,salary\neng,100\neng,90\nops,70\nhr,50\nhr,60\n,120\n";
    for (query, expected) in [
        (
            "SELECT dept, COUNT(*) AS n FROM input GROUP BY dept HAVING COUNT(*) > 1 ORDER BY dept",
            "dept,n\neng,2\nhr,2\n",
        ),
        (
            "SELECT dept FROM input GROUP BY dept HAVING SUM(salary) > 100 AND COUNT(*) > 1 ORDER BY dept",
            "dept\neng\nhr\n",
        ),
        (
            "SELECT COUNT(*) AS n FROM input HAVING COUNT(*) > 100",
            "n\n",
        ),
    ] {
        assert_eq!(run_sql(input, query), expected, "{query}");
    }
}

#[test]
fn sql_distinct_aggregates_skip_nulls_and_repeats() {
    let input = "dept,salary\neng,100\neng,100\nops,70\nhr,50\nhr,50\n,120\n";
    let query = "SELECT COUNT(DISTINCT dept) AS d, COUNT(dept) AS c, SUM(DISTINCT salary) AS s, \
                 AVG(DISTINCT salary) AS a FROM input";

    assert_eq!(run_sql(input, query), "d,c,s,a\n3,5,340,85.0\n");
}

#[test]
fn sql_population_statistics_divide_by_the_row_count() {
    let input = "v\n2\n4\n4\n4\n5\n5\n7\n9\n";
    let query = "SELECT STDDEV_POP(v) AS sp, VAR_POP(v) AS vp, VARIANCE(v) AS vs FROM input";

    let content = run_sql(input, query);

    assert!(
        content.starts_with("sp,vp,vs\n2.0,4.0,4.5714285714285"),
        "population statistics use n, the sample variance n - 1: {content}"
    );
}
