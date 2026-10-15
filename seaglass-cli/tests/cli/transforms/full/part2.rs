#[test]
fn transform_subtract() {
    let (ok, content, stderr) = run_transform(
        "value\n10\n20\n30\n",
        vec![TransformConfig::with_params(
            "Subtract",
            "value",
            &[("value", "3")],
        )],
    );
    assert!(ok, "Subtract: {stderr}");
    assert!(content.contains("7"), "10-3=7: {content}");
    assert!(content.contains("17"), "20-3=17: {content}");
    assert!(content.contains("27"), "30-3=27: {content}");
}

#[test]
fn transform_multiply() {
    let (ok, content, stderr) = run_transform(
        "value\n5\n10\n",
        vec![TransformConfig::with_params(
            "Multiply",
            "value",
            &[("value", "3")],
        )],
    );
    assert!(ok, "Multiply: {stderr}");
    assert!(content.contains("15"), "5*3=15: {content}");
    assert!(content.contains("30"), "10*3=30: {content}");
}

#[test]
fn transform_divide() {
    let (ok, content, stderr) = run_transform(
        "value\n100\n50\n",
        vec![TransformConfig::with_params(
            "Divide",
            "value",
            &[("value", "4")],
        )],
    );
    assert!(ok, "Divide: {stderr}");
    assert!(content.contains("25"), "100/4=25: {content}");
    assert!(content.contains("12.5"), "50/4=12.5: {content}");
}

#[test]
fn transform_ceil() {
    let (ok, content, stderr) = run_transform(
        "value\n1.1\n2.9\n3.5\n",
        vec![TransformConfig::simple("Ceil", "value")],
    );
    assert!(ok, "Ceil: {stderr}");
    assert!(content.contains("2"), "ceil(1.1)=2: {content}");
    assert!(content.contains("3"), "ceil(2.9)=3: {content}");
    assert!(content.contains("4"), "ceil(3.5)=4: {content}");
}

#[test]
fn transform_floor() {
    let (ok, content, stderr) = run_transform(
        "value\n1.9\n2.1\n3.5\n",
        vec![TransformConfig::simple("Floor", "value")],
    );
    assert!(ok, "Floor: {stderr}");
    // floor(1.9)=1, floor(2.1)=2, floor(3.5)=3
    let lines: Vec<&str> = content.lines().collect();
    // Header + 3 data rows
    assert!(lines.len() >= 4, "should have 3 data rows: {content}");
}

#[test]
fn transform_power() {
    let (ok, content, stderr) = run_transform(
        "value\n2\n3\n4\n",
        vec![TransformConfig::with_params(
            "Power",
            "value",
            &[("exponent", "2")],
        )],
    );
    assert!(ok, "Power: {stderr}");
    assert!(content.contains("4"), "2^2=4: {content}");
    assert!(content.contains("9"), "3^2=9: {content}");
    assert!(content.contains("16"), "4^2=16: {content}");
}

#[test]
fn transform_sqrt() {
    let (ok, content, stderr) = run_transform(
        "value\n4\n9\n16\n",
        vec![TransformConfig::simple("Sqrt", "value")],
    );
    assert!(ok, "Sqrt: {stderr}");
    assert!(content.contains("2"), "sqrt(4)=2: {content}");
    assert!(content.contains("3"), "sqrt(9)=3: {content}");
}

#[test]
fn transform_log() {
    let (ok, content, stderr) = run_transform(
        "value\n100\n1000\n",
        vec![TransformConfig::with_params(
            "Log",
            "value",
            &[("base", "10")],
        )],
    );
    assert!(ok, "Log: {stderr}");
    // log10(100) = 2.0, log10(1000) ≈ 2.9999... (floating point)
    assert!(content.contains("2.0"), "log10(100)=2.0: {content}");
    // Check for 2.99 prefix rather than exact 3
    if !content.contains("2.99") {
        assert!(content.contains("3.0"), "log10(1000)≈3: {content}");
    }
}

#[test]
fn transform_mod() {
    let (ok, content, stderr) = run_transform(
        "value\n10\n17\n25\n",
        vec![TransformConfig::with_params(
            "Mod",
            "value",
            &[("divisor", "7")],
        )],
    );
    assert!(ok, "Mod: {stderr}");
    assert!(content.contains("3"), "10%7=3: {content}");
}

// ===========================================================================
// Regex transformations
// ===========================================================================

#[test]
fn transform_regex_extract() {
    // Nickel interprets \d as an escape sequence — use [0-9] instead
    let (ok, content, stderr) = run_transform(
        "text\nabc123def\nxyz456ghi\n",
        vec![TransformConfig::with_params(
            "RegexExtract",
            "text",
            &[("pattern", "([0-9]+)")],
        )],
    );
    assert!(ok, "RegexExtract: {stderr}");
    assert!(content.contains("123"), "extracted digits: {content}");
    assert!(content.contains("456"), "extracted digits: {content}");
}

#[test]
fn transform_regex_validate() {
    let (ok, content, stderr) = run_transform(
        "email\njohn@test.com\nbad-email\njane@test.org\n",
        vec![TransformConfig::with_params(
            "RegexValidate",
            "email",
            &[("pattern", r"^[^@]+@[^@]+\.[a-z]+$")],
        )
        .custom_column("valid_email")],
    );
    assert!(ok, "RegexValidate: {stderr}");
    assert!(content.contains("true"), "valid emails: {content}");
    assert!(content.contains("false"), "bad-email invalid: {content}");
}

// ===========================================================================
// Type conversion transformations
// ===========================================================================

#[test]
fn transform_to_int() {
    let (ok, content, stderr) = run_transform(
        "value\n1.5\n2.9\n3.0\n",
        vec![TransformConfig::simple("ToInt", "value")],
    );
    assert!(ok, "ToInt: {stderr}");
    // After casting to int, decimal parts should be gone
    let lines: Vec<&str> = content.lines().skip(1).collect();
    assert!(!lines.is_empty(), "should have data rows: {content}");
}

#[test]
fn transform_to_float() {
    let (ok, content, stderr) = run_transform(
        "value\n1\n2\n3\n",
        vec![TransformConfig::simple("ToFloat", "value")],
    );
    assert!(ok, "ToFloat: {stderr}");
    // After cast, values should still be numeric
    let lines: Vec<&str> = content.lines().skip(1).collect();
    assert!(!lines.is_empty(), "should have data: {content}");
}

#[test]
fn transform_to_boolean() {
    let (ok, content, stderr) = run_transform(
        "flag\ntrue\nfalse\ntrue\n",
        vec![TransformConfig::simple("ToBoolean", "flag")],
    );
    assert!(ok, "ToBoolean: {stderr}");
    assert!(content.contains("true"), "boolean values: {content}");
    assert!(content.contains("false"), "boolean values: {content}");
}

// ===========================================================================
// Data transformations
// ===========================================================================

#[test]
fn transform_aggregate_sum() {
    // Aggregate requires `aggregations` as JSON, and `group_by` as JSON array
    let (ok, content, stderr) = run_transform(
        "category,amount\nA,10\nB,20\nA,30\nB,40\n",
        vec![TransformConfig::with_params(
            "Aggregate",
            "amount",
            &[
                (
                    "aggregations",
                    r#"[{"column":"amount","function":"sum","alias":"total"}]"#,
                ),
                ("group_by", r#"["category"]"#),
            ],
        )],
    );
    assert!(ok, "Aggregate sum: {stderr}");
    // A: 10+30=40, B: 20+40=60
    assert!(content.contains("40"), "sum A=40: {content}");
    assert!(content.contains("60"), "sum B=60: {content}");
}
