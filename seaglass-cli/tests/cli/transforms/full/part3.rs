#[test]
fn transform_count() {
    let (ok, content, stderr) = run_transform(
        "name,city\nAlice,NYC\nBob,LA\nCharlie,NYC\nDiana,LA\nEve,NYC\n",
        vec![TransformConfig::with_params(
            "Count",
            "name",
            &[("group_by", "city")],
        )],
    );
    assert!(ok, "Count: {stderr}");
    // NYC: 3, LA: 2
    assert!(content.contains("3"), "NYC count=3: {content}");
    assert!(content.contains("2"), "LA count=2: {content}");
}

#[test]
fn transform_min() {
    let (ok, content, stderr) = run_transform(
        "category,value\nA,10\nA,5\nA,20\nB,30\nB,15\n",
        vec![TransformConfig::with_params(
            "Min",
            "value",
            &[("group_by", "category")],
        )],
    );
    assert!(ok, "Min: {stderr}");
    assert!(content.contains("5"), "min A=5: {content}");
    assert!(content.contains("15"), "min B=15: {content}");
}

#[test]
fn transform_max() {
    let (ok, content, stderr) = run_transform(
        "category,value\nA,10\nA,5\nA,20\nB,30\nB,15\n",
        vec![TransformConfig::with_params(
            "Max",
            "value",
            &[("group_by", "category")],
        )],
    );
    assert!(ok, "Max: {stderr}");
    assert!(content.contains("20"), "max A=20: {content}");
    assert!(content.contains("30"), "max B=30: {content}");
}

#[test]
fn transform_average() {
    let (ok, content, stderr) = run_transform(
        "category,value\nA,10\nA,20\nB,30\nB,40\n",
        vec![TransformConfig::with_params(
            "Average",
            "value",
            &[("group_by", "category")],
        )],
    );
    assert!(ok, "Average: {stderr}");
    assert!(content.contains("15"), "avg A=15: {content}");
    assert!(content.contains("35"), "avg B=35: {content}");
}

#[test]
fn transform_sum() {
    let (ok, content, stderr) = run_transform(
        "category,value\nA,10\nA,20\nB,30\n",
        vec![TransformConfig::with_params(
            "Sum",
            "value",
            &[("group_by", "category")],
        )],
    );
    assert!(ok, "Sum: {stderr}");
    assert!(content.contains("30"), "sum A=30: {content}");
}

#[test]
fn transform_group_by() {
    // GroupBy requires `columns` and `aggregations` as JSON
    let (ok, content, stderr) = run_transform(
        "dept,name,salary\nEng,Alice,100\nEng,Bob,120\nSales,Charlie,90\n",
        vec![TransformConfig::with_params(
            "GroupBy",
            "salary",
            &[
                ("columns", "dept"),
                (
                    "aggregations",
                    r#"[{"column":"salary","function":"sum","alias":"total_salary"}]"#,
                ),
            ],
        )],
    );
    assert!(ok, "GroupBy: {stderr}");
    assert!(content.contains("220"), "Eng salary sum=220: {content}");
    assert!(content.contains("90"), "Sales salary sum=90: {content}");
}

// ===========================================================================
// Conditional transformations
// ===========================================================================

#[test]
fn transform_conditional_replace() {
    // ConditionalReplace: condition values must be 'quoted' for SQL-style parsing
    let (ok, content, stderr) = run_transform(
        "status,name\nactive,Alice\ninactive,Bob\nactive,Charlie\n",
        vec![TransformConfig::with_params(
            "ConditionalReplace",
            "status",
            &[
                ("condition", "status = 'inactive'"),
                ("if_true", "disabled"),
                ("if_false", "active"),
            ],
        )],
    );
    assert!(ok, "ConditionalReplace: {stderr}");
    assert!(content.contains("disabled"), "inactive→disabled: {content}");
    assert!(content.contains("active"), "active unchanged: {content}");
}

#[test]
fn transform_conditional_null() {
    let (ok, content, stderr) = run_transform(
        "value,flag\n100,true\n200,false\n300,true\n",
        vec![TransformConfig::with_params(
            "ConditionalNull",
            "value",
            &[("condition", "flag = false")],
        )],
    );
    assert!(ok, "ConditionalNull: {stderr}");
    // value=200 where flag=false should become null
    assert!(content.contains("100"), "true row kept: {content}");
    assert!(content.contains("300"), "true row kept: {content}");
}

#[test]
fn transform_conditional_transform() {
    // ConditionalTransform: condition values must be 'quoted'
    let (ok, content, stderr) = run_transform(
        "name,role\nalice,manager\nbob,intern\ncharlie,manager\n",
        vec![TransformConfig::with_params(
            "ConditionalTransform",
            "name",
            &[
                ("condition", "role = 'manager'"),
                ("transformation", "UpperCase"),
            ],
        )],
    );
    assert!(ok, "ConditionalTransform: {stderr}");
    assert!(content.contains("ALICE"), "manager uppercased: {content}");
    assert!(content.contains("bob"), "intern unchanged: {content}");
}

#[test]
fn transform_conditional_cast() {
    // `docs/transformations.md`: only the rows where the condition holds are cast, and the
    // column is widened to a type that holds both results, so the untouched row renders in
    // the widened type.
    let (ok, content, stderr) = run_transform(
        "value,kind\n3,num\n4,txt\n",
        vec![TransformConfig::with_params(
            "ConditionalCast",
            "value",
            &[("condition", "kind = 'num'"), ("to_type", "Float64")],
        )],
    );
    assert!(ok, "ConditionalCast: {stderr}");
    assert!(
        content.contains("3.0") && content.contains("4.0"),
        "both rows render in the widened float column: {content}"
    );
}

#[test]
fn conditional_cast_boolean_text_nulls_unconvertible_values() {
    let (ok, content, stderr) = run_transform(
        "value,kind\ntrue,a\nyes,a\nmaybe,a\n",
        vec![TransformConfig::with_params(
            "ConditionalCast",
            "value",
            &[("condition", "kind = 'a'"), ("to_type", "Boolean")],
        )],
    );
    assert!(ok, "ConditionalCast Boolean on text: {stderr}");
    assert_eq!(
        content,
        "value,kind\ntrue,a\ntrue,a\n,a\n",
        "unconvertible text becomes null"
    );
}

#[test]
fn conditional_cast_boolean_refuses_a_date_column() {
    let (ok, _content, stderr) = run_transform(
        "day\n2024-01-15\n",
        vec![
            TransformConfig::with_params("ParseDate", "day", &[("format", "%Y-%m-%d")]),
            TransformConfig::with_params(
                "ConditionalCast",
                "day",
                &[("condition", "day IS NOT NULL"), ("to_type", "Boolean")],
            ),
        ],
    );
    assert!(!ok, "ConditionalCast Boolean on a date must fail: {stderr}");
    assert!(
        stderr.contains("a Boolean conditional cast cannot combine with a date")
            && stderr.contains("FormatDate")
            && stderr.contains("ToBoolean"),
        "the failure explains the incompatible branches: {stderr}"
    );
}

#[test]
fn null_text_column_passes_through_text_steps() {
    let (ok, content, stderr) = run_transform(
        "x\n1\n",
        vec![
            TransformConfig::with_params(
                "SqlQuery",
                "*",
                &[("query", "SELECT NULL AS v FROM input")],
            ),
            TransformConfig::simple("UpperCase", "v"),
        ],
    );
    assert!(ok, "text steps on a null column: {stderr}");
    assert_eq!(content, "v\n\n", "the null value stays null");
}

// ===========================================================================
// DateTime transformations (using string dates)
// ===========================================================================

#[test]
fn transform_parse_date_and_extract_year() {
    let (ok, content, stderr) = run_transform(
        "date_str\n2024-01-15\n2023-06-30\n2025-12-01\n",
        vec![
            TransformConfig::with_params("ParseDate", "date_str", &[("format", "%Y-%m-%d")]),
            TransformConfig::simple("ExtractYear", "date_str").custom_column("year"),
        ],
    );
    assert!(ok, "ParseDate+ExtractYear: {stderr}");
    assert!(content.contains("year"), "year column: {content}");
    assert!(content.contains("2024"), "year 2024: {content}");
    assert!(content.contains("2023"), "year 2023: {content}");
}

#[test]
fn extract_hour_requires_a_datetime() {
    let (ok, _content, stderr) = run_transform(
        "date_str\n2024-01-15\n",
        vec![
            TransformConfig::with_params("ParseDate", "date_str", &[("format", "%Y-%m-%d")]),
            TransformConfig::simple("ExtractHour", "date_str"),
        ],
    );
    assert!(!ok, "ExtractHour on a date must fail: {stderr}");
    assert!(
        stderr.contains("ExtractHour needs a datetime column")
            && stderr.contains("a date has no time of day"),
        "the failure explains the date input: {stderr}"
    );
}

#[test]
fn transform_extract_month() {
    let (ok, content, stderr) = run_transform(
        "date_str\n2024-01-15\n2024-06-30\n2024-12-01\n",
        vec![
            TransformConfig::with_params("ParseDate", "date_str", &[("format", "%Y-%m-%d")]),
            TransformConfig::simple("ExtractMonth", "date_str").custom_column("month"),
        ],
    );
    assert!(ok, "ExtractMonth: {stderr}");
    assert!(content.contains("month"), "month column: {content}");
    assert!(content.contains("1"), "January=1: {content}");
    assert!(content.contains("6"), "June=6: {content}");
    assert!(content.contains("12"), "December=12: {content}");
}

#[test]
fn transform_extract_day() {
    let (ok, content, stderr) = run_transform(
        "date_str\n2024-01-15\n2024-06-30\n2024-12-01\n",
        vec![
            TransformConfig::with_params("ParseDate", "date_str", &[("format", "%Y-%m-%d")]),
            TransformConfig::simple("ExtractDay", "date_str").custom_column("day"),
        ],
    );
    assert!(ok, "ExtractDay: {stderr}");
    assert!(content.contains("day"), "day column: {content}");
    assert!(content.contains("15"), "day 15: {content}");
    assert!(content.contains("30"), "day 30: {content}");
}

#[test]
fn transform_extract_quarter() {
    let (ok, content, stderr) = run_transform(
        "date_str\n2024-02-15\n2024-05-30\n2024-09-01\n2024-11-15\n",
        vec![
            TransformConfig::with_params("ParseDate", "date_str", &[("format", "%Y-%m-%d")]),
            TransformConfig::simple("ExtractQuarter", "date_str").custom_column("quarter"),
        ],
    );
    assert!(ok, "ExtractQuarter: {stderr}");
    assert!(content.contains("quarter"), "quarter column: {content}");
    assert!(content.contains("1"), "Q1: {content}");
    assert!(content.contains("2"), "Q2: {content}");
    assert!(content.contains("3"), "Q3: {content}");
    assert!(content.contains("4"), "Q4: {content}");
}

#[test]
fn transform_extract_weekday() {
    let (ok, content, stderr) = run_transform(
        "date_str\n2024-01-01\n2024-01-06\n",
        vec![
            TransformConfig::with_params("ParseDate", "date_str", &[("format", "%Y-%m-%d")]),
            TransformConfig::simple("ExtractWeekday", "date_str").custom_column("weekday"),
        ],
    );
    assert!(ok, "ExtractWeekday: {stderr}");
    assert!(content.contains("weekday"), "weekday column: {content}");
    // 2024-01-01 is Monday=1, 2024-01-06 is Saturday=6
    assert!(content.contains("1"), "Monday=1: {content}");
    assert!(content.contains("6"), "Saturday=6: {content}");
}
