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
fn floor_ceil_and_round_keep_integers_exact() {
    let input = "value\n9007199254740993\n1234567890123456789\n-7\n";
    for (name, transforms) in [
        ("Floor", vec![TransformConfig::simple("Floor", "value")]),
        ("Ceil", vec![TransformConfig::simple("Ceil", "value")]),
        (
            "Round0",
            vec![TransformConfig::with_params(
                "Round",
                "value",
                &[("decimals", "0")],
            )],
        ),
        (
            "Round1",
            vec![TransformConfig::with_params(
                "Round",
                "value",
                &[("decimals", "1")],
            )],
        ),
    ] {
        let (ok, content, stderr) = run_transform(input, transforms);
        assert!(ok, "{name}: {stderr}");
        assert!(
            content.contains("9007199254740993")
                && content.contains("1234567890123456789")
                && content.contains("-7"),
            "{name} lost integer precision: {content}"
        );
        assert!(
            !content.contains(".0"),
            "{name} changed integer type: {content}"
        );
    }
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
        "value\n100\n1000\n1000000\n",
        vec![TransformConfig::with_params(
            "Log",
            "value",
            &[("base", "10")],
        )],
    );
    assert!(ok, "Log: {stderr}");
    // log10 is exact on powers of ten; ln(1000) / ln(10) printed 2.9999999999999996.
    assert_eq!(content, "value\n2.0\n3.0\n6.0\n");
}

#[test]
fn transform_log_defaults_to_the_natural_logarithm() {
    // The docs promise the natural logarithm when no base is given; the registry default
    // was 10, which turned e into 0.4342944819032518.
    let (ok, content, stderr) = run_transform(
        "value\n1\n2.718281828459045\n0\n-1\n",
        vec![TransformConfig::simple("Log", "value")],
    );
    assert!(ok, "Log without a base: {stderr}");
    // Zero and negative inputs have no real logarithm and read as NaN.
    assert_eq!(content, "value\n0.0\n1.0\nNaN\nNaN\n");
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

#[test]
fn transform_regex_validate_expands_predefined_pattern_shortcuts() {
    // `:email` names a whole-value email regex. Run as written it only matched the text
    // ":email", so every row read false.
    let (ok, content, stderr) = run_transform(
        "id,email\n1,a@b.co\n2,not-an-email\n3,x.y@z.org\n",
        vec![
            TransformConfig::with_params("RegexValidate", "email", &[("pattern", ":email")])
                .custom_column("valid_email"),
        ],
    );
    assert!(ok, "RegexValidate :email: {stderr}");
    assert_eq!(
        content,
        "id,email,valid_email\n1,a@b.co,true\n2,not-an-email,false\n3,x.y@z.org,true\n"
    );
}

#[test]
fn transform_regex_replace_and_extract_expand_predefined_pattern_shortcuts() {
    // Shortcuts match the whole value: a value that is entirely a phone number or ZIP code
    // is replaced or extracted, anything else is left alone or becomes null.
    let (ok, content, stderr) = run_transform(
        "id,phone,zip\n1,(555) 123-4567,12345-6789\n2,call me,1234\n",
        vec![
            TransformConfig::with_params(
                "RegexReplace",
                "phone",
                &[("pattern", ":phone"), ("replacement", "XXX-XXX-XXXX")],
            ),
            TransformConfig::with_params("RegexExtract", "zip", &[("pattern", ":zip")]),
        ],
    );
    assert!(ok, "RegexReplace and RegexExtract shortcuts: {stderr}");
    assert_eq!(
        content,
        "id,phone,zip\n1,XXX-XXX-XXXX,12345-6789\n2,call me,\n"
    );
}

#[test]
fn transform_regex_validate_keeps_unknown_colon_patterns_literal() {
    // Only known shortcut names expand; any other pattern is a regex as written.
    let (ok, content, stderr) = run_transform(
        "text\nid:nosuchname\nplain\n",
        vec![
            TransformConfig::with_params("RegexValidate", "text", &[("pattern", ":nosuchname")])
                .custom_column("hit"),
        ],
    );
    assert!(ok, "RegexValidate unknown shortcut: {stderr}");
    assert_eq!(content, "text,hit\nid:nosuchname,true\nplain,false\n");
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
    // Float columns truncate toward zero.
    assert_eq!(content, "value\n1\n2\n3\n");
}

#[test]
fn transform_to_int_truncates_decimal_and_exponent_text() {
    // The stray `abc` keeps the column as text, so every value arrives as a string.
    // `123.45` and `1e3` must convert like float columns do instead of becoming null,
    // and an id above 2^53 must keep every digit rather than pass through a float.
    let (ok, content, stderr) = run_transform(
        "value\n123.45\n-8.99\n-0.5\n7\n1e3\n9007199254740993\nabc\n99999999999999999999\n",
        vec![TransformConfig::simple("ToInt", "value")],
    );
    assert!(ok, "ToInt on text: {stderr}");
    assert_eq!(
        content,
        "value\n123\n-8\n0\n7\n1000\n9007199254740993\n\n\n"
    );
}

#[test]
fn transform_to_int_and_float_trim_surrounding_whitespace() {
    let (ok, content, stderr) = run_transform(
        "value\n\" 5 \"\n\" 1.5 \"\n",
        vec![TransformConfig::simple("ToInt", "value")],
    );
    assert!(ok, "ToInt on padded text: {stderr}");
    assert_eq!(content, "value\n5\n1\n");

    let (ok, content, stderr) = run_transform(
        "value\n\" 5 \"\n\" 1.5 \"\n",
        vec![TransformConfig::simple("ToFloat", "value")],
    );
    assert!(ok, "ToFloat on padded text: {stderr}");
    assert_eq!(content, "value\n5.0\n1.5\n");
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
    assert_ne!(lines.len(), 0, "should have data: {content}");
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

#[test]
fn to_boolean_refuses_a_date_column() {
    let (ok, _content, stderr) = run_transform(
        "day\n2024-01-15\n",
        vec![
            TransformConfig::with_params("ParseDate", "day", &[("format", "%Y-%m-%d")]),
            TransformConfig::simple("ToBoolean", "day"),
        ],
    );
    assert!(!ok, "ToBoolean on a date column must fail: {stderr}");
    assert!(
        stderr.contains("ToBoolean needs a text, numeric, or boolean column")
            && stderr.contains("use FormatDate to render a temporal column as text first"),
        "the failure names the temporal source: {stderr}"
    );
}

#[test]
fn transform_to_boolean_accepts_common_spellings_and_numeric_flags() {
    // Spellings compare without case or edge whitespace; anything else is null.
    let (ok, content, stderr) = run_transform(
        "id,flag\n1,Yes\n2,NO\n3, y \n4,T\n5,true\n6,maybe\n",
        vec![TransformConfig::simple("ToBoolean", "flag")],
    );
    assert!(ok, "ToBoolean on text: {stderr}");
    assert_eq!(
        content,
        "id,flag\n1,true\n2,false\n3,true\n4,true\n5,true\n6,\n"
    );

    // A 0/1 column is read as integers, which the default lists still cover.
    let (ok, content, stderr) = run_transform(
        "id,flag\n1,1\n2,0\n3,2\n",
        vec![TransformConfig::simple("ToBoolean", "flag")],
    );
    assert!(ok, "ToBoolean on integers: {stderr}");
    assert_eq!(content, "id,flag\n1,true\n2,false\n3,\n");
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
